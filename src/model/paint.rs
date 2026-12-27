//! What areas and lines are painted with.

use serde::{Deserialize, Serialize};

use super::{BlendMode, Color, Id};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GradientStop {
    /// 0.0 to 1.0.
    pub position: f32,
    pub color: Color,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    /// CSS angle in degrees: 0 points up, 90 points right. Unused for radial
    /// and diamond gradients.
    pub angle: f32,
    /// At least two, sorted by position.
    pub stops: Vec<GradientStop>,
}

impl Gradient {
    pub fn between(from: Color, to: Color) -> Self {
        let stop = |position, color| GradientStop { position, color };
        Self {
            angle: 180.0,
            stops: vec![stop(0.0, from), stop(1.0, to)],
        }
    }

    /// Start and end points inside a `width` x `height` box, matching CSS.
    pub fn line(&self, width: f32, height: f32) -> ([f32; 2], [f32; 2]) {
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let half = ((width * sin).abs() + (height * cos).abs()) / 2.0;
        let (cx, cy) = (width / 2.0, height / 2.0);
        (
            [cx - sin * half, cy + cos * half],
            [cx + sin * half, cy - cos * half],
        )
    }

    /// The color at a position from 0.0 to 1.0.
    pub fn color_at(&self, position: f32) -> Color {
        let after = self.stops.iter().position(|s| s.position > position);
        match after {
            Some(0) => self.stops[0].color,
            Some(index) => {
                let (from, to) = (self.stops[index - 1], self.stops[index]);
                let share = (position - from.position) / (to.position - from.position);
                from.color.lerp(to.color, share)
            }
            None => self.stops.last().map_or(Color::BLACK, |stop| stop.color),
        }
    }
}

/// How a picture is placed inside the shape that it fills.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageFit {
    /// Covers the whole shape and cuts off what does not fit.
    #[default]
    Cover,
    /// Shows the whole picture and leaves the rest empty.
    Contain,
    Stretch,
    /// Repeats the picture at its own size.
    Tile,
}

impl ImageFit {
    pub const ALL: [Self; 4] = [Self::Cover, Self::Contain, Self::Stretch, Self::Tile];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paint {
    Solid(Color),
    Linear(Gradient),
    Radial(Gradient),
    /// Turns clockwise around the center, starting at the gradient's angle.
    Angular(Gradient),
    /// Runs from the center to the middle of each side.
    Diamond(Gradient),
    Image {
        image: Id,
        #[serde(default)]
        fit: ImageFit,
    },
}

impl Paint {
    /// A single color standing in for the whole paint.
    pub fn main_color(&self) -> Color {
        const GRAY: Color = Color::rgb(0x808080);
        match self {
            Self::Solid(color) => *color,
            Self::Image { .. } => GRAY,
            _ => {
                let first = self.gradient().and_then(|g| g.stops.first());
                first.map_or(Color::BLACK, |stop| stop.color)
            }
        }
    }

    pub fn gradient(&self) -> Option<&Gradient> {
        match self {
            Self::Linear(g) | Self::Radial(g) | Self::Angular(g) | Self::Diamond(g) => Some(g),
            Self::Solid(_) | Self::Image { .. } => None,
        }
    }

    pub fn gradient_mut(&mut self) -> Option<&mut Gradient> {
        match self {
            Self::Linear(g) | Self::Radial(g) | Self::Angular(g) | Self::Diamond(g) => Some(g),
            Self::Solid(_) | Self::Image { .. } => None,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.gradient().is_none_or(|gradient| {
            gradient.angle.is_finite()
                && gradient.stops.len() >= 2
                && gradient.stops.iter().all(|s| s.position.is_finite())
        })
    }
}

/// One layer of paint on a shape or line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fill {
    pub paint: Paint,
    #[serde(default = "super::yes")]
    pub visible: bool,
    /// 0.0 (transparent) to 1.0 (opaque).
    #[serde(default = "super::one")]
    pub opacity: f32,
    /// How it mixes with the fills below it.
    #[serde(default)]
    pub blend: BlendMode,
    /// The palette color that a solid paint follows.
    #[serde(default)]
    pub style: Option<Id>,
}

impl Fill {
    pub const fn new(paint: Paint) -> Self {
        Self {
            paint,
            visible: true,
            opacity: 1.0,
            blend: BlendMode::Normal,
            style: None,
        }
    }

    pub const fn solid(color: Color) -> Self {
        Self::new(Paint::Solid(color))
    }

    pub fn is_shown(&self) -> bool {
        self.visible && self.opacity > 0.0
    }

    /// The main color, with the opacity of the fill.
    pub fn main_color(&self) -> Color {
        let color = self.paint.main_color();
        let alpha = f32::from(color.0[3]) * self.opacity.clamp(0.0, 1.0);
        color.with_alpha(alpha.round() as u8)
    }

    pub fn is_valid(&self) -> bool {
        self.opacity.is_finite() && self.paint.is_valid()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_line_matches_css() {
        let mut gradient = Gradient::between(Color::BLACK, Color::WHITE);
        let near =
            |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 0.001 && (a[1] - b[1]).abs() < 0.001;
        let (start, end) = gradient.line(100.0, 50.0);
        assert!(near(start, [50.0, 0.0]) && near(end, [50.0, 50.0]));
        gradient.angle = 90.0;
        let (start, end) = gradient.line(100.0, 50.0);
        assert!(near(start, [0.0, 25.0]) && near(end, [100.0, 25.0]));
    }

    #[test]
    fn gradients_mix_between_their_stops() {
        let mut gradient = Gradient::between(Color::BLACK, Color::WHITE);
        gradient.stops[0].position = 0.5;
        assert_eq!(gradient.color_at(0.2), Color::BLACK);
        assert_eq!(gradient.color_at(0.75).0, [128, 128, 128, 255]);
        assert_eq!(gradient.color_at(1.0), Color::WHITE);
    }
}
