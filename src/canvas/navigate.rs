//! Moving around: panning, zooming and flying to content.

use eframe::egui::{Modifiers, PointerButton, Response, Ui, Vec2};

use crate::model::Bounds;
use crate::ui::motion;

use super::Canvas;
use super::input::Drag;
use super::view::{Flight, View};

impl Canvas {
    /// Brings `content` into view.
    pub fn show_area(&mut self, content: Bounds) {
        self.fit = Some(content);
    }

    pub fn zoom_by(&mut self, factor: f32) {
        self.zoom_to(self.goal().zoom * factor);
    }

    pub fn zoom_to(&mut self, zoom: f32) {
        let mut goal = self.goal();
        goal.zoom_at(self.size / 2.0, zoom / goal.zoom);
        self.fly_to(goal);
    }

    /// The view once everything has come to rest.
    fn goal(&self) -> View {
        self.flight.map_or(self.view, |flight| flight.to)
    }

    fn fly_to(&mut self, to: View) {
        self.flight = Some(Flight {
            from: self.view,
            to,
            start: None,
        });
    }

    pub(super) fn fly(&mut self, ui: &Ui) {
        let is_new = self.projection.is_none();
        if let Some(content) = self.fit.take() {
            let mut goal = self.view;
            goal.fit(content, self.size);
            self.fly_to(goal);
        }
        let Some(flight) = &mut self.flight else {
            return;
        };
        let now = ui.input(|i| i.time);
        let start = *flight.start.get_or_insert(now);
        let t = if is_new {
            1.0
        } else {
            motion::progress(ui.ctx(), start, motion::SLOW)
        };
        self.view = flight.from.toward(flight.to, t);
        self.last_view_change = now;
        if t >= 1.0 {
            self.flight = None;
        }
    }

    pub(super) fn navigate(&mut self, ui: &Ui, response: &Response) {
        let zoom_before = self.view.zoom;
        let mut moved = Vec2::ZERO;
        if response.dragged_by(PointerButton::Middle) || matches!(self.drag, Some(Drag::Pan)) {
            moved += response.drag_delta();
        }
        if let Some(pointer) = response.hover_pos() {
            let (scroll, zoom, alt) = ui.input(|i| {
                (
                    i.smooth_scroll_delta(),
                    i.zoom_delta(),
                    i.modifiers.matches_logically(Modifiers::ALT),
                )
            });
            let center = pointer - response.rect.min;
            if zoom != 1.0 {
                self.view.zoom_at(center, zoom);
            } else if alt {
                self.view.zoom_at(center, (scroll.y / 200.0).exp());
            } else {
                moved += scroll;
            }
        }
        self.view.pan(moved);
        if moved != Vec2::ZERO || self.view.zoom != zoom_before {
            self.last_view_change = ui.input(|i| i.time);
            self.flight = None;
        }
    }
}
