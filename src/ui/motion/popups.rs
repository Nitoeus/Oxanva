//! Opening and closing of menus, dialogs and tooltips.

use eframe::egui::emath::TSTransform;
use eframe::egui::epaint::ClippedShape;
use eframe::egui::layers::ShapeIdx;
use eframe::egui::{Context, Id, LayerId, Order, Shape, TextureId, vec2};

use super::{NORMAL, QUICK, is_reduced, progress};

/// How far popups move while they appear.
const RISE: f32 = 6.0;

struct Shown {
    layer: LayerId,
    since: f64,
    shapes: Vec<ClippedShape>,
}

struct Closed {
    since: f64,
    shapes: Vec<ClippedShape>,
}

/// Lets menus, dialogs, messages and tooltips rise into place, and fade away
/// once they are closed.
#[derive(Default)]
pub struct Popups {
    shown: Vec<Shown>,
    closed: Vec<Closed>,
}

impl Popups {
    /// Call this at the end of a frame, when all popups are painted.
    pub fn animate(&mut self, ctx: &Context) {
        if is_reduced(ctx) {
            *self = Self::default();
            return;
        }
        let now = ctx.input(|i| i.time);
        let layers = ctx.memory(|memory| memory.areas().visible_layer_ids());
        let mut shown = Vec::new();
        for layer in layers {
            if !matches!(layer.order, Order::Foreground | Order::Tooltip) {
                continue;
            }
            let shapes = lasting_shapes(ctx, layer);
            if shapes.is_empty() {
                continue;
            }
            let known = self.shown.iter().find(|shown| shown.layer == layer);
            let since = known.map_or(now, |known| known.since);
            let rest = 1.0 - progress(ctx, since, NORMAL);
            if rest > 0.0 {
                rise(ctx, layer, rest);
            }
            shown.push(Shown {
                layer,
                since,
                shapes,
            });
        }
        for old in std::mem::replace(&mut self.shown, shown) {
            if !self.shown.iter().any(|shown| shown.layer == old.layer) {
                self.closed.push(Closed {
                    since: now,
                    shapes: old.shapes,
                });
            }
        }
        self.closed.retain(|closed| {
            let rest = 1.0 - progress(ctx, closed.since, QUICK);
            let layer = LayerId::new(Order::Middle, Id::unique("closed popups"));
            let mut painter = ctx.layer_painter(layer);
            painter.set_opacity(rest);
            for entry in &closed.shapes {
                let painter = painter.with_clip_rect(entry.clip_rect);
                painter.add(entry.shape.clone());
            }
            rest > 0.0
        });
    }
}

/// Moves everything in a layer except for the shade behind a dialog.
fn rise(ctx: &Context, layer: LayerId, rest: f32) {
    let window = ctx.content_rect();
    let transform = TSTransform::from_translation(vec2(0.0, -RISE * rest));
    ctx.graphics_mut(|graphics| {
        let list = graphics.entry(layer);
        let covers = |entry: &ClippedShape| {
            let bounds = entry.shape.visual_bounding_rect();
            bounds.expand(1.0).contains_rect(window)
        };
        let shade = list.all_entries().position(covers);
        let start = ShapeIdx(shade.map_or(0, |index| index + 1));
        let end = list.next_idx();
        list.transform_range(start, end, transform);
    });
}

/// What a layer shows, without pictures, as those may be gone once it closes.
fn lasting_shapes(ctx: &Context, layer: LayerId) -> Vec<ClippedShape> {
    ctx.graphics(|graphics| {
        let entries = graphics
            .get(layer)
            .into_iter()
            .flat_map(|l| l.all_entries());
        let lasting = |entry: &&ClippedShape| {
            entry.shape != Shape::Noop && entry.shape.texture_id() == TextureId::default()
        };
        entries.filter(lasting).cloned().collect()
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::frame;
    use super::*;

    #[test]
    fn closed_popups_fade_away() {
        let ctx = Context::default();
        let mut popups = Popups::default();
        let mut at = |time: f64, is_open: bool| {
            frame(&ctx, time, |ui| {
                if is_open {
                    let area = eframe::egui::Area::new(Id::unique("menu"));
                    let area = area.order(Order::Foreground);
                    area.show(ui.ctx(), |ui| ui.label("Menu"));
                }
                popups.animate(ui.ctx());
            });
            (popups.shown.len(), popups.closed.len())
        };
        at(0.0, true);
        assert_eq!(at(0.1, true), (1, 0));
        assert_eq!(at(0.5, false), (0, 1));
        assert_eq!(at(0.55, false), (0, 1));
        assert_eq!(at(0.7, false), (0, 0));
    }
}
