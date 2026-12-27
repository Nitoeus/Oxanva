//! Pan, zoom and the conversion between canvas and screen.

use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

use crate::model::Bounds;

use super::{Canvas, Tool};

const MIN_ZOOM: f32 = 0.02;
const MAX_ZOOM: f32 = 64.0;
/// Free space around content that is zoomed to fit.
const FIT_MARGIN: f32 = 48.0;

/// Which part of the canvas is visible.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Screen points per canvas unit.
    pub zoom: f32,
    /// Position of the canvas origin, from the top-left corner of the area.
    offset: Vec2,
}

impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            offset: vec2(FIT_MARGIN, FIT_MARGIN),
        }
    }
}

impl View {
    pub fn pan(&mut self, distance: Vec2) {
        self.offset += distance;
    }

    /// Zooms while the canvas point under `center` stays where it is.
    /// `center` is relative to the top-left corner of the area.
    pub fn zoom_at(&mut self, center: Vec2, factor: f32) {
        self.zoom_to(center, self.zoom * factor);
    }

    /// Like `zoom_at`, but to a fixed zoom.
    pub fn zoom_to(&mut self, center: Vec2, zoom: f32) {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.offset = center + (self.offset - center) * (zoom / self.zoom);
        self.zoom = zoom;
    }

    pub fn fit(&mut self, content: Bounds, area: Vec2) {
        let space = (area - Vec2::splat(2.0 * FIT_MARGIN)).max(Vec2::splat(20.0));
        let zoom = (space.x / content.width.max(1.0)).min(space.y / content.height.max(1.0));
        // Small items should not fill the whole screen.
        self.zoom = zoom.clamp(MIN_ZOOM, 4.0);
        let [x, y] = content.center();
        self.offset = area / 2.0 - vec2(x, y) * self.zoom;
    }

    /// The view on the way from this one to another. All points move in
    /// straight lines.
    pub fn toward(self, other: Self, t: f32) -> Self {
        // Rounding must not leave it slightly off at the end.
        if t >= 1.0 {
            return other;
        }
        Self {
            zoom: self.zoom + (other.zoom - self.zoom) * t,
            offset: self.offset + (other.offset - self.offset) * t,
        }
    }

    pub fn projection(&self, area: Rect, pixels_per_point: f32) -> Projection {
        // Whole pixels keep pictures sharp while panning.
        let round = |value: f32| (value * pixels_per_point).round() / pixels_per_point;
        let origin = area.min + self.offset;
        Projection {
            area,
            origin: pos2(round(origin.x), round(origin.y)),
            zoom: self.zoom,
            pixels_per_point,
        }
    }
}

impl Canvas {
    /// Where items and the whole canvas are on the screen, unless something is
    /// being drawn, moved or typed.
    pub fn at_rest(&self, items: Bounds) -> Option<(Rect, Rect)> {
        let is_busy = self.is_dragging() || self.is_typing() || self.is_editing_path();
        let projection = self
            .projection
            .filter(|_| !is_busy && self.tool() == Tool::Select)?;
        Some((projection.rect(items), projection.area))
    }
}

/// A smooth change from one view to another.
#[derive(Clone, Copy)]
pub struct Flight {
    pub from: View,
    pub to: View,
    /// Set in the first frame that shows it.
    pub start: Option<f64>,
}

/// The view during one frame.
#[derive(Clone, Copy, Debug)]
pub struct Projection {
    pub area: Rect,
    pub origin: Pos2,
    pub zoom: f32,
    pub pixels_per_point: f32,
}

impl Projection {
    pub fn to_screen(self, [x, y]: [f32; 2]) -> Pos2 {
        self.origin + vec2(x, y) * self.zoom
    }

    pub fn to_canvas(self, point: Pos2) -> [f32; 2] {
        let offset = (point - self.origin) / self.zoom;
        [offset.x, offset.y]
    }

    pub fn rect(&self, bounds: Bounds) -> Rect {
        Rect::from_min_max(
            self.to_screen([bounds.x, bounds.y]),
            self.to_screen([bounds.right(), bounds.bottom()]),
        )
    }

    /// Physical pixels per canvas unit.
    pub fn scale(&self) -> f32 {
        self.zoom * self.pixels_per_point
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Rect {
        Rect::from_min_size(pos2(100.0, 50.0), vec2(800.0, 600.0))
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let mut view = View::default();
        let pointer = pos2(420.0, 333.0);
        let before = view.projection(area(), 1.0).to_canvas(pointer);
        for factor in [1.5, 0.3, 7.0] {
            view.zoom_at(pointer - area().min, factor);
        }
        let after = view.projection(area(), 4.0).to_canvas(pointer);
        assert!((before[0] - after[0]).abs() < 0.2 && (before[1] - after[1]).abs() < 0.2);
        view.zoom_at(Vec2::ZERO, 1.0e9);
        assert_eq!(view.zoom, MAX_ZOOM);
    }

    #[test]
    fn fitting_centers_the_content() {
        let mut view = View::default();
        let content = Bounds::new(500.0, 500.0, 1920.0, 1080.0);
        view.fit(content, area().size());
        let projection = view.projection(area(), 1.0);
        let shown = projection.rect(content);
        assert!(area().contains_rect(shown));
        assert!((shown.center() - area().center()).length() < 1.0);
    }
}
