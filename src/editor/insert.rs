//! Creating new items.

use std::collections::HashMap;
use std::sync::Arc;

use crate::model::{
    Artboard, Bounds, Color, Document, Id, ImageAsset, ImageContent, ImageFit, Node, NodeKind,
    Paint, PaintSlot, PathData, Stroke, TextContent, geometry_map,
};
use crate::ops::components;

use super::Editor;

/// What new shapes are filled with.
pub const SHAPE_FILL: Color = Color::rgb(0xD8D2D5);
/// The color of new texts and lines.
pub const DARK: Color = Color::rgb(0x2A2025);
/// Space between neighboring artboards.
const BOARD_GAP: f32 = 80.0;

/// Gives a node and everything inside it ids of the project. `images` maps the
/// picture ids that the nodes come with.
fn adopt(document: &mut Document, node: &mut Node, images: &HashMap<Id, Id>) {
    node.id = document.allocate_id();
    let fills = node.fills.iter_mut();
    let fills = fills.chain(node.strokes.iter_mut().map(|stroke| &mut stroke.fill));
    let paints = fills.filter_map(|fill| match &mut fill.paint {
        Paint::Image { image, .. } => Some(image),
        _ => None,
    });
    for image in paints {
        *image = images.get(image).copied().unwrap_or(*image);
    }
    match &mut node.kind {
        NodeKind::Image(content) => {
            content.image = images.get(&content.image).copied().unwrap_or(content.image);
        }
        NodeKind::Group { children, .. } => {
            for child in children {
                adopt(document, Arc::make_mut(child), images);
            }
        }
        _ => {}
    }
}

/// Adds a picture to the project. The same file is stored only once.
fn embed(document: &mut Document, name: &str, data: Vec<u8>, size: [u32; 2]) -> Id {
    let known = document.images.iter().find(|image| image.data == data);
    if let Some(image) = known {
        return image.id;
    }
    let id = document.allocate_id();
    document.images.push(Arc::new(ImageAsset {
        id,
        name: name.to_owned(),
        width: size[0],
        height: size[1],
        data,
    }));
    id
}

/// Makes an imported drawing part of the project. The nodes point to the
/// pictures by their ids.
pub fn adopt_drawing(document: &mut Document, mut node: Node, pictures: Vec<ImageAsset>) -> Node {
    let images = pictures.into_iter().map(|picture| {
        let size = [picture.width, picture.height];
        let id = embed(document, &picture.name, picture.data, size);
        (picture.id, id)
    });
    let images = images.collect();
    adopt(document, &mut node, &images);
    node
}

impl Editor {
    /// Adds a node to the active artboard and selects it. `bounds` are canvas
    /// coordinates.
    pub fn add_node(&mut self, name: &str, bounds: Bounds, kind: NodeKind) -> Option<Id> {
        let board = self.board()?;
        let (board, origin) = (board.id, board.bounds);
        let bounds = bounds.translated(-origin.x, -origin.y);
        let id = self.edit(|document| {
            let id = document.allocate_id();
            let mut node = Node::new(id, name, bounds, kind);
            match &node.kind {
                NodeKind::Line => node.strokes = vec![Stroke::new(DARK, 2.0)],
                NodeKind::Text(_) => node.set_fill(Paint::Solid(DARK)),
                NodeKind::Image(_) | NodeKind::Instance { .. } | NodeKind::Group { .. } => {}
                NodeKind::Path { path } if path.contours.iter().any(|c| !c.closed) => {
                    node.strokes = vec![Stroke::new(DARK, 2.0)];
                }
                _ => node.set_fill(Paint::Solid(SHAPE_FILL)),
            }
            document.push(board, node);
            id
        })?;
        self.select(vec![id]);
        Some(id)
    }

    /// Adds a line between two canvas points.
    pub fn add_line(&mut self, from: [f32; 2], to: [f32; 2]) -> Option<Id> {
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let length = dx.hypot(dy);
        let bounds = Bounds::new(
            (from[0] + to[0] - length) / 2.0,
            (from[1] + to[1]) / 2.0,
            length,
            0.0,
        );
        let id = self.add_node("Line", bounds, NodeKind::Line)?;
        self.edit_merged(id, |document| {
            if let Some(node) = document.node_mut(id) {
                node.rotation = dy.atan2(dx).to_degrees();
            }
        });
        Some(id)
    }

    /// Adds a path given in canvas coordinates.
    pub fn add_path(&mut self, path: &PathData) -> Option<Id> {
        let (bounds, path) = path.normalized()?;
        self.add_node("Path", bounds, NodeKind::Path { path })
    }

    pub fn add_text(&mut self, text: &str, bounds: Bounds) -> Option<Id> {
        let mut content = TextContent::new(text, 24.0);
        // A dragged box fixes the width; a click makes text that grows.
        content.auto_size = bounds.width < 8.0;
        self.add_node("Text", bounds, NodeKind::Text(content))
    }

    /// Embeds a picture file and places it around `center`, or in the middle of
    /// the artboard.
    pub fn add_image(
        &mut self,
        name: &str,
        data: Vec<u8>,
        [width, height]: [u32; 2],
        center: Option<[f32; 2]>,
    ) -> Option<Id> {
        let size = [width as f32, height as f32];
        let center = center.unwrap_or(self.board()?.bounds.center());
        let scale = self.fitting_scale(size)?;
        let size = size.map(|side| (side * scale).round());
        let bounds = Bounds::new(
            (center[0] - size[0] / 2.0).round(),
            (center[1] - size[1] / 2.0).round(),
            size[0].max(1.0),
            size[1].max(1.0),
        );
        let board = self.board?;
        let origin = self.board()?.bounds;
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        let id = self.edit(|document| {
            let image = embed(document, name, data, [width, height]);
            let id = document.allocate_id();
            let kind = NodeKind::Image(ImageContent {
                image,
                crop: [0.0; 4],
                nine_slice: None,
            });
            let bounds = bounds.translated(-origin.x, -origin.y);
            document.push(board, Node::new(id, stem, bounds, kind));
            id
        })?;
        self.select(vec![id]);
        Some(id)
    }

    /// How much something new has to shrink so that it does not cover the
    /// whole artboard.
    pub fn fitting_scale(&self, size: [f32; 2]) -> Option<f32> {
        let board = self.board()?.bounds;
        let fit = (board.width * 0.8 / size[0]).min(board.height * 0.8 / size[1]);
        Some(fit.min(1.0))
    }

    /// Places an imported drawing of the given size around `center`, or in the
    /// middle of the artboard. The nodes point to the pictures by their ids.
    pub fn add_drawing(
        &mut self,
        mut node: Node,
        pictures: Vec<ImageAsset>,
        size: [f32; 2],
        center: Option<[f32; 2]>,
    ) -> Option<Id> {
        let board = self.board()?;
        let (board, area) = (board.id, board.bounds);
        let center = center.unwrap_or(area.center());
        let x = (center[0] - size[0] / 2.0 - area.x).round();
        let y = (center[1] - size[1] / 2.0 - area.y).round();
        node.bounds = node.bounds.translated(x, y);
        let id = self.edit(|document| {
            let node = adopt_drawing(document, node, pictures);
            let id = node.id;
            document.push(board, node);
            id
        })?;
        self.select(vec![id]);
        Some(id)
    }

    /// Paints the selected items with a picture file.
    pub fn fill_with_image(&mut self, slot: PaintSlot, name: &str, data: Vec<u8>, size: [u32; 2]) {
        let ids = self.selection.clone();
        self.edit(|document| {
            let image = embed(document, name, data, size);
            for id in ids {
                if let Some(fill) = document.node_mut(id).and_then(|node| slot.of(node)) {
                    let fit = match fill.paint {
                        Paint::Image { fit, .. } => fit,
                        _ => ImageFit::Cover,
                    };
                    fill.paint = Paint::Image { image, fit };
                    fill.style = None;
                }
            }
        });
    }

    /// Places an instance on the active artboard. Returns `None` if the
    /// component would contain itself.
    pub fn add_instance(&mut self, component: Id, center: Option<[f32; 2]>) -> Option<Id> {
        let board = self.board()?;
        let (board, bounds) = (board.id, board.bounds);
        let center = center.unwrap_or(bounds.center());
        let center = [center[0] - bounds.x, center[1] - bounds.y];
        let id = self.edit(|d| components::add_instance(d, component, board, center))??;
        self.select(vec![id]);
        Some(id)
    }

    /// Adds an artboard to the right of the others.
    pub fn add_board(&mut self, name: &str, [width, height]: [f32; 2]) -> Option<Id> {
        self.component = None;
        let boards = &self.document().artboards;
        let right = boards.iter().map(|b| b.bounds.right()).reduce(f32::max);
        let top = boards.iter().map(|b| b.bounds.y).reduce(f32::min);
        let x = right.map_or(0.0, |right| right + BOARD_GAP);
        let bounds = Bounds::new(x, top.unwrap_or(0.0), width, height);
        self.add_board_at(name, bounds)
    }

    pub fn add_board_at(&mut self, name: &str, bounds: Bounds) -> Option<Id> {
        self.component = None;
        let id = self.edit(|document| document.add_artboard(name, bounds))?;
        self.select_board(id);
        Some(id)
    }

    /// Adds finished artboards, such as a template, next to the existing ones.
    pub fn add_boards(&mut self, build: impl FnOnce(&mut Document) -> Vec<Artboard>) {
        self.component = None;
        let right = self.document().artboards.iter();
        let right = right.map(|b| b.bounds.right()).reduce(f32::max);
        let start = right.map_or(0.0, |right| right + BOARD_GAP);
        let first = self.edit(|document| {
            let boards = build(document);
            let first = boards.first().map(|board| board.id);
            for mut board in boards {
                board.bounds.x += start;
                document.artboards.push(Arc::new(board));
            }
            first
        });
        if let Some(Some(board)) = first {
            self.select_board(board);
        }
    }
}

/// Replaces the outline of a path node. `path` is in the node's coordinates
/// before the change, and stays in place on the canvas.
pub fn set_path(node: &mut Node, path: &PathData) {
    let transform = node.transform();
    let Some((bounds, normalized)) = path.normalized() else {
        return;
    };
    let center = geometry_map(transform, bounds.center());
    node.bounds = Bounds::new(
        center[0] - bounds.width / 2.0,
        center[1] - bounds.height / 2.0,
        bounds.width,
        bounds.height,
    );
    node.kind = NodeKind::Path { path: normalized };
}
