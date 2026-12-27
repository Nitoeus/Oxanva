//! What a node is and the settings that go with it.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::Node;
use crate::model::{Id, Override, PathData, State, TextAlign, TextContent};

/// Whether content can be scrolled sideways and up and down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scroll {
    pub horizontal: bool,
    pub vertical: bool,
}

impl Scroll {
    pub const ALL: [Self; 4] = [
        Self::new(false, false),
        Self::new(false, true),
        Self::new(true, false),
        Self::new(true, true),
    ];

    pub const fn new(horizontal: bool, vertical: bool) -> Self {
        Self {
            horizontal,
            vertical,
        }
    }

    pub fn is_on(self) -> bool {
        self.horizontal || self.vertical
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NodeKind {
    Rectangle {
        /// Top-left, top-right, bottom-right, bottom-left.
        corner_radii: [f32; 4],
        /// 0.0 for circular corners, up to 1.0 for corners that flow softly
        /// into the sides.
        #[serde(default)]
        smoothing: f32,
    },
    Ellipse {
        #[serde(default)]
        arc: ArcShape,
    },
    Polygon {
        sides: u32,
    },
    Star {
        points: u32,
        /// Size of the inner corners compared to the outer ones, 0.0 to 1.0.
        inner: f32,
    },
    /// Runs along the top edge of `bounds`; `rotation` gives its angle.
    Line,
    Path {
        path: PathData,
    },
    Text(TextContent),
    Image(ImageContent),
    Group {
        /// Bottom to top.
        children: Vec<Arc<Node>>,
        #[serde(default)]
        layout: GroupLayout,
        /// The bottom child cuts out the others instead of being drawn.
        #[serde(default)]
        mask: bool,
    },
    Instance {
        component: Id,
        state: State,
        #[serde(default)]
        overrides: Vec<Override>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageContent {
    pub image: Id,
    /// Share cut from the left, top, right and bottom, each 0.0 to 1.0.
    #[serde(default)]
    pub crop: [f32; 4],
    /// Left, top, right and bottom borders, in image pixels, that keep their
    /// size when the node is resized.
    #[serde(default)]
    pub nine_slice: Option<[f32; 4]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupLayout {
    #[default]
    Free,
    /// Places children one after another and hugs them.
    Stack {
        direction: Direction,
        gap: f32,
        padding: f32,
        align: TextAlign,
    },
    /// Draws the children once per cell.
    Repeat {
        columns: u32,
        rows: u32,
        gap: [f32; 2],
        cell: [f32; 2],
    },
}

impl GroupLayout {
    /// Offsets at which the children are drawn.
    pub fn offsets(&self) -> Vec<[f32; 2]> {
        let Self::Repeat {
            columns,
            rows,
            gap,
            cell,
        } = self
        else {
            return vec![[0.0; 2]];
        };
        (0..*rows)
            .flat_map(|row| (0..*columns).map(move |column| (column, row)))
            .map(|(column, row)| {
                [
                    column as f32 * (cell[0] + gap[0]),
                    row as f32 * (cell[1] + gap[1]),
                ]
            })
            .collect()
    }
}

/// The part of an ellipse that is there.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArcShape {
    /// Degrees clockwise from the top.
    pub start: f32,
    /// Degrees from the start to the end; 360 is a full circle.
    pub sweep: f32,
    /// Size of the hole compared to the whole, 0.0 to 1.0.
    pub hole: f32,
}

impl Default for ArcShape {
    fn default() -> Self {
        Self::FULL
    }
}

impl ArcShape {
    pub const FULL: Self = Self {
        start: 0.0,
        sweep: 360.0,
        hole: 0.0,
    };
}

impl NodeKind {
    /// A whole ellipse.
    pub const ELLIPSE: Self = Self::Ellipse {
        arc: ArcShape::FULL,
    };

    pub const fn rectangle(corner_radii: [f32; 4]) -> Self {
        Self::Rectangle {
            corner_radii,
            smoothing: 0.0,
        }
    }
}
