//! Short-lived outlines around what an AI changed.

use eframe::egui::{Painter, Shape, Stroke, Ui};

use crate::model::Id;
use crate::ui::motion;

use super::transform::Frame;
use super::{Projection, Stage};

/// Seconds until an outline starts to fade.
const STAY: f64 = 1.6;
const FADE: f64 = 0.8;
/// A big change is easy to see without every single outline.
const MOST: usize = 200;

#[derive(Default)]
pub(super) struct Marks(Vec<(Id, f64)>);

impl Marks {
    pub fn add(&mut self, ids: Vec<Id>, now: f64) {
        self.0.retain(|(id, _)| !ids.contains(id));
        self.0.extend(ids.into_iter().map(|id| (id, now)));
        let extra = self.0.len().saturating_sub(MOST);
        self.0.drain(..extra);
    }

    pub fn paint(
        &mut self,
        ui: &Ui,
        painter: &Painter,
        projection: &Projection,
        stage: &Stage<'_>,
    ) {
        let now = ui.input(|i| i.time);
        self.0.retain(|(_, since)| now - since < STAY + FADE);
        let Some(oldest) = self.0.first().map(|(_, since)| now - since) else {
            return;
        };
        if oldest < STAY {
            ui.ctx().request_repaint_after_secs((STAY - oldest) as f32);
        } else {
            ui.ctx().request_repaint();
        }
        let document = stage.editor.document();
        let boards = stage.editor.boards();
        for (id, since) in &self.0 {
            let frame = match boards.iter().find(|board| board.id == *id) {
                Some(board) => Some(Frame::from_bounds(board.bounds)),
                // Nodes on another page are not visible.
                None => document
                    .board_of(*id)
                    .filter(|owner| boards.iter().any(|board| board.id == *owner))
                    .and_then(|_| Frame::of(document, &[*id])),
            };
            let Some(frame) = frame else {
                continue;
            };
            let age = now - since;
            let is_fading = age > STAY && !motion::is_reduced(ui.ctx());
            let strength = if is_fading {
                1.0 - ((age - STAY) / FADE) as f32
            } else {
                1.0
            };
            let color = stage.palette.guide.gamma_multiply(strength);
            let points = frame.corners().map(|corner| projection.to_screen(corner));
            let fill = color.gamma_multiply(0.12);
            let stroke = Stroke::new(1.5, color);
            painter.add(Shape::convex_polygon(points.into(), fill, stroke));
        }
    }

    #[cfg(test)]
    pub fn ids(&self) -> Vec<Id> {
        self.0.iter().map(|(id, _)| *id).collect()
    }
}
