//! Draws artboards from cached pictures, one per top-level node.
//!
//! Moving a node or the view only moves its picture. A node is painted again
//! when it changes, or once zooming has come to rest.

mod pick;
mod source;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{Color32, ColorImage, Painter, Rect, TextureHandle, TextureOptions, pos2, vec2};
use tiny_skia::{Pixmap, Transform};

use crate::model::{Artboard, Bounds, Color, Component, Document, Id, Node};
use crate::ops::components;
use crate::render::{ImageCache, Scene, depends_on_backdrop};

use super::view::Projection;

/// Painting time per frame for pictures that are merely out of date.
const REFRESH_BUDGET: Duration = Duration::from_millis(8);
/// Painting time per frame for pictures that do not exist yet.
const FIRST_BUDGET: Duration = Duration::from_millis(40);
/// Larger nodes are only painted around the visible part.
const WHOLE_LIMIT: f32 = 2048.0;
const MAX_SIDE: f32 = 4096.0;
/// Pictures that were not shown for this many frames are dropped.
const KEEP_FRAMES: u64 = 240;

#[derive(Clone, Copy)]
pub struct Look {
    /// The view or a node is moving, so speed matters more than sharpness.
    pub moving: bool,
    pub opacity: f32,
}

#[derive(Default)]
pub struct NodeCache {
    entries: HashMap<(Id, Id), Entry>,
    images: ImageCache,
    frame: u64,
    spent: Duration,
    is_behind: bool,
}

/// What a picture was painted from.
struct Source {
    node: Arc<Node>,
    /// Filled when the node shows components.
    components: Vec<Arc<Component>>,
    /// Filled when the node changes how things below it look.
    below: Option<(Option<Color>, Vec<Arc<Node>>)>,
}

struct Entry {
    source: Source,
    /// Everything the node paints, relative to its top-left corner.
    extent: Bounds,
    /// The part of `extent` that is in the picture.
    area: Bounds,
    scale: f32,
    /// Fraction of a pixel by which the node was off the pixel grid.
    phase: [f32; 2],
    /// Pixels from the node's corner to the picture's.
    offset: [f32; 2],
    texture: Option<TextureHandle>,
    last_used: u64,
}

impl NodeCache {
    pub fn begin_frame(&mut self) {
        self.frame += 1;
        self.spent = Duration::ZERO;
        self.is_behind = false;
        let oldest = self.frame.saturating_sub(KEEP_FRAMES);
        self.entries.retain(|_, entry| entry.last_used >= oldest);
    }

    /// Whether some pictures still have to be painted in the next frame.
    pub fn is_behind(&self) -> bool {
        self.is_behind
    }

    pub fn draw_board(
        &mut self,
        painter: &Painter,
        projection: &Projection,
        document: &Document,
        board: &Artboard,
        look: Look,
    ) {
        let frame = projection.rect(board.bounds);
        let painter = painter.with_clip_rect(painter.clip_rect().intersect(frame));
        if !painter.clip_rect().is_positive() {
            return;
        }
        if let Some(color) = board.background {
            let [r, g, b, a] = color.0;
            let color = Color32::from_rgba_unmultiplied(r, g, b, a);
            painter.rect_filled(frame, 0.0, color.gamma_multiply(look.opacity));
        }
        for (index, node) in board.nodes.iter().enumerate() {
            if node.visible && node.opacity > 0.0 {
                self.draw_node(&painter, projection, document, board, index, look);
            }
        }
    }

    fn draw_node(
        &mut self,
        painter: &Painter,
        projection: &Projection,
        document: &Document,
        board: &Artboard,
        index: usize,
        look: Look,
    ) {
        let node = &board.nodes[index];
        let key = (board.id, node.id);
        let scale = projection.scale();
        let corner = [
            board.bounds.x + node.bounds.x,
            board.bounds.y + node.bounds.y,
        ];
        let on_screen = projection.to_screen(corner) * projection.pixels_per_point;
        let phase = [on_screen.x.rem_euclid(1.0), on_screen.y.rem_euclid(1.0)];

        let entry = self.entries.remove(&key);
        let entry = entry.filter(|entry| entry.extent.is_valid());
        let is_current = entry
            .as_ref()
            .is_some_and(|entry| entry.source.is_current(document, board, index));
        let extent = match &entry {
            Some(entry) if is_current => entry.extent,
            _ => Scene {
                document,
                images: &self.images,
            }
            .visual_bounds(node)
            .transformed(node.transform())
            .translated(-node.bounds.x, -node.bounds.y),
        };
        let clip = painter.clip_rect();
        let visible = Bounds::from_corners(
            projection.to_canvas(clip.min),
            projection.to_canvas(clip.max),
        )
        .translated(-corner[0], -corner[1]);
        let Some(needed) = intersection(extent, visible) else {
            // Keep the picture for when the node comes back into view.
            if let Some(entry) = entry.filter(|_| is_current) {
                self.entries.insert(key, entry);
            }
            return;
        };

        let is_sharp = |entry: &Entry| {
            let off = |axis: usize| {
                let distance = (entry.phase[axis] - phase[axis]).abs();
                distance.min(1.0 - distance)
            };
            look.moving || (entry.scale == scale && off(0) < 0.02 && off(1) < 0.02)
        };
        let is_done = is_current
            && entry.as_ref().is_some_and(|entry| {
                entry.texture.is_some() && is_sharp(entry) && covers(entry.area, needed)
            });
        let budget = if entry.as_ref().is_some_and(|entry| entry.texture.is_some()) {
            REFRESH_BUDGET
        } else {
            FIRST_BUDGET
        };
        let mut entry = entry;
        if !is_done {
            if self.spent < budget {
                let started = Instant::now();
                let old = entry.and_then(|entry| entry.texture);
                let source = Source::new(document, board, index);
                let place = Place {
                    extent,
                    needed,
                    scale,
                    phase,
                };
                entry = Some(self.paint(painter, document, board, index, source, place, old));
                self.spent += started.elapsed();
            } else {
                self.is_behind = true;
            }
        }
        if let Some(mut entry) = entry {
            entry.last_used = self.frame;
            entry.show(
                painter,
                projection,
                [on_screen.x, on_screen.y],
                look.opacity,
            );
            self.entries.insert(key, entry);
        }
    }

    #[expect(clippy::too_many_arguments, reason = "all describe one picture")]
    fn paint(
        &self,
        painter: &Painter,
        document: &Document,
        board: &Artboard,
        index: usize,
        source: Source,
        place: Place,
        old: Option<TextureHandle>,
    ) -> Entry {
        let Place {
            extent,
            needed,
            scale,
            phase,
        } = place;
        let fits = extent.width.max(extent.height) * scale <= WHOLE_LIMIT;
        let margin = needed.width.max(needed.height) * 0.25;
        let area = if fits {
            extent
        } else {
            intersection(extent, needed.expanded(margin)).unwrap_or(needed)
        };
        let left = (phase[0] + area.x * scale).floor();
        let top = (phase[1] + area.y * scale).floor();
        let side = |start: f32, end: f32| (end.ceil() - start).clamp(1.0, MAX_SIDE) as u32;
        let width = side(left, phase[0] + area.right() * scale);
        let height = side(top, phase[1] + area.bottom() * scale);

        let node = &board.nodes[index];
        let texture = Pixmap::new(width, height).map(|mut picture| {
            let transform = Transform::from_scale(scale, scale).post_translate(
                phase[0] - left - node.bounds.x * scale,
                phase[1] - top - node.bounds.y * scale,
            );
            let scene = Scene {
                document,
                images: &self.images,
            };
            if source.below.is_some() {
                scene.draw_board_below(&mut picture, transform, board, index + 1);
            } else {
                scene.draw_node(&mut picture, transform, node);
            }
            let size = [width as usize, height as usize];
            let image = ColorImage::from_rgba_premultiplied(size, picture.data());
            match old {
                Some(mut texture) => {
                    texture.set(image, TextureOptions::LINEAR);
                    texture
                }
                None => painter
                    .ctx()
                    .load_texture("node", image, TextureOptions::LINEAR),
            }
        });
        Entry {
            source,
            extent,
            area,
            scale,
            phase,
            offset: [left, top],
            texture,
            last_used: self.frame,
        }
    }
}

struct Place {
    extent: Bounds,
    needed: Bounds,
    scale: f32,
    phase: [f32; 2],
}

impl Entry {
    fn show(&self, painter: &Painter, projection: &Projection, corner: [f32; 2], opacity: f32) {
        let Some(texture) = &self.texture else {
            return;
        };
        let factor = projection.scale() / self.scale;
        let start: [f32; 2] = std::array::from_fn(|axis| {
            if factor == 1.0 {
                (corner[axis] - self.phase[axis]).round() + self.offset[axis]
            } else {
                corner[axis] + (self.offset[axis] - self.phase[axis]) * factor
            }
        });
        let points = projection.pixels_per_point;
        let rect = Rect::from_min_size(
            pos2(start[0], start[1]) / points,
            texture.resolution_vec2() * factor / points,
        );
        let uv = Rect::from_min_size(pos2(0.0, 0.0), vec2(1.0, 1.0));
        let tint = Color32::WHITE.gamma_multiply(opacity);
        painter.image(texture.id(), rect, uv, tint);
    }
}

fn intersection(a: Bounds, b: Bounds) -> Option<Bounds> {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (right, bottom) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (right > x && bottom > y).then(|| Bounds::new(x, y, right - x, bottom - y))
}

fn covers(area: Bounds, needed: Bounds) -> bool {
    const TOLERANCE: f32 = 0.01;
    area.x <= needed.x + TOLERANCE
        && area.y <= needed.y + TOLERANCE
        && area.right() >= needed.right() - TOLERANCE
        && area.bottom() >= needed.bottom() - TOLERANCE
}
