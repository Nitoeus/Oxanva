use serde::{Deserialize, Serialize};

use super::{Color, Fill};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeAlign {
    Inside,
    #[default]
    Center,
    Outside,
}

impl StrokeAlign {
    pub const ALL: [Self; 3] = [Self::Inside, Self::Center, Self::Outside];
}

/// The shape of open ends and dashes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeCap {
    #[default]
    Flat,
    Round,
    Square,
}

impl StrokeCap {
    pub const ALL: [Self; 3] = [Self::Flat, Self::Round, Self::Square];
}

/// The shape of corners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}

impl StrokeJoin {
    pub const ALL: [Self; 3] = [Self::Miter, Self::Round, Self::Bevel];
}

/// What an open line ends with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineEnd {
    #[default]
    None,
    Arrow,
    Triangle,
    Circle,
    Bar,
}

impl LineEnd {
    pub const ALL: [Self; 5] = [
        Self::None,
        Self::Arrow,
        Self::Triangle,
        Self::Circle,
        Self::Bar,
    ];
    /// Length of the longest end compared to the width of the line.
    pub const REACH: f32 = 4.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub fill: Fill,
    pub width: f32,
    #[serde(default)]
    pub align: StrokeAlign,
    /// Dash and gap length; `None` draws a solid line.
    #[serde(default)]
    pub dash: Option<[f32; 2]>,
    #[serde(default)]
    pub cap: StrokeCap,
    #[serde(default)]
    pub join: StrokeJoin,
    #[serde(default)]
    pub start: LineEnd,
    #[serde(default)]
    pub end: LineEnd,
}

impl Stroke {
    pub const fn new(color: Color, width: f32) -> Self {
        Self {
            fill: Fill::solid(color),
            width,
            align: StrokeAlign::Center,
            dash: None,
            cap: StrokeCap::Flat,
            join: StrokeJoin::Miter,
            start: LineEnd::None,
            end: LineEnd::None,
        }
    }

    pub fn is_shown(&self) -> bool {
        self.fill.is_shown() && self.width > 0.0
    }

    pub fn has_ends(&self) -> bool {
        self.start != LineEnd::None || self.end != LineEnd::None
    }

    /// How far the stroke reaches beyond the shape. Mitered corners reach
    /// further than half the width.
    pub fn outset(&self) -> f32 {
        if self.has_ends() {
            return self.width * LineEnd::REACH;
        }
        match self.align {
            StrokeAlign::Inside => 0.0,
            StrokeAlign::Center => self.width * 2.0,
            StrokeAlign::Outside => self.width * 4.0,
        }
    }

    pub fn is_valid(&self) -> bool {
        let [dash, gap] = self.dash.unwrap_or_default();
        self.fill.is_valid() && [self.width, dash, gap].iter().all(|v| v.is_finite())
    }
}
