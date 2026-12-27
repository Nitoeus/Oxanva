//! Document data. Knows nothing about the user interface.

mod artboard;
mod blend;
mod color;
mod component;
mod document;
mod effect;
#[cfg(test)]
pub mod fixtures;
mod geometry;
mod history;
mod image_asset;
mod node;
mod paint;
mod paint_slot;
mod path_data;
mod prototype;
mod stroke;
mod style;
mod text_content;
mod text_span;
mod tree;

pub use artboard::{Artboard, Guide, LayoutGrid};
pub use blend::BlendMode;
pub use color::Color;
pub use component::{Component, ComponentState, Override, State};
pub use document::Document;
pub use effect::{Effect, EffectKind};
pub use geometry::{Anchor, Axis, Bounds, Constraints, map as geometry_map};
pub use history::History;
pub use image_asset::{ImageAsset, decode_base64, encode_base64};
pub use node::{ArcShape, Direction, GroupLayout, ImageContent, Node, NodeKind, Scroll};
pub use paint::{Fill, Gradient, GradientStop, ImageFit, Paint};
pub use paint_slot::PaintSlot;
pub use path_data::{Contour, PathData, PathPoint};
pub use prototype::{Action, GamepadButton, Link, Transition, Trigger};
pub use stroke::{LineEnd, Stroke, StrokeAlign, StrokeCap, StrokeJoin};
pub use style::{NamedColor, NamedEffects, NamedTextStyle};
pub use text_content::{TextAlign, TextCase, TextContent, VerticalAlign};
pub use text_span::{LetterLook, Letters, TextSpan};

/// Identifies artboards, nodes, components, images, links and styles. Unique
/// within a document and never reused.
pub type Id = u64;

// Defaults for values that are missing in a file.

fn yes() -> bool {
    true
}

fn one() -> f32 {
    1.0
}
