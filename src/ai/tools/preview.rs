//! Pictures of artboards and items.

use std::sync::Arc;

use serde::Deserialize;
use tiny_skia::{Color, Pixmap, Transform};

use crate::editor::Editor;
use crate::io::export::encode_png;
use crate::model::{Bounds, Document, Id, State};
use crate::render::{ImageCache, Scene};

use super::ToolOutput;

/// Longest side in pixels. Larger pictures cost more and show little more.
const SIDE: f32 = 1400.0;
/// Small items are enlarged by up to this much.
const ZOOM: f32 = 3.0;
/// Space around a single item.
const MARGIN: f32 = 12.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    id: Option<Id>,
}

/// Everything needed to draw on another thread.
pub struct Picture {
    document: Arc<Document>,
    board: Id,
    /// The part to show, on the canvas.
    area: Bounds,
}

pub fn prepare(editor: &Editor, args: &Preview) -> Result<Picture, String> {
    let document = Arc::clone(editor.document());
    let id = args.id.or(editor.board_id());
    let id = id.ok_or("there is no artboard yet")?;
    let component = document.component(id);
    let shown = component.and_then(|component| component.board(State::Default));
    let (board, area) = if let Some(board) = shown.or(document.board(id)) {
        (board.id, board.bounds)
    } else {
        let board = document.board_of(id);
        let board = board.ok_or_else(|| format!("nothing has the id {id}"))?;
        let images = ImageCache::default();
        let scene = Scene {
            document: &document,
            images: &images,
        };
        let area = scene.nodes_area(&[id]);
        let area = area.ok_or("this item has no size")?;
        (board, area.expanded(MARGIN))
    };
    Ok(Picture {
        document,
        board,
        area,
    })
}

impl Picture {
    pub fn draw(&self) -> Result<ToolOutput, String> {
        let (area, longest) = (self.area, self.area.width.max(self.area.height));
        let scale = (SIDE / longest.max(1.0)).min(ZOOM);
        let side = |length: f32| (length * scale).ceil().max(1.0) as u32;
        let (width, height) = (side(area.width), side(area.height));
        let mut target = Pixmap::new(width, height).ok_or("the picture is too large")?;
        // Shows that nothing is there, and keeps dark and light items visible.
        target.fill(Color::from_rgba8(0xBE, 0xBE, 0xC4, 255));
        let board = self.document.board(self.board);
        let board = board.ok_or("the artboard is gone")?;
        let images = ImageCache::default();
        let scene = Scene {
            document: &self.document,
            images: &images,
        };
        let origin = [board.bounds.x - area.x, board.bounds.y - area.y];
        let transform = Transform::from_scale(scale, scale).pre_translate(origin[0], origin[1]);
        scene.draw_board(&mut target, transform, board);
        Ok(ToolOutput {
            text: format!(
                "{} at {}%, {width} x {height} pixels",
                board.name,
                (scale * 100.0).round()
            ),
            png: Some(encode_png(&target)?),
        })
    }
}
