//! Adding and changing artboards.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::editor::Editor;
use crate::model::{Artboard, Bounds, Color, Document, Id};
use crate::ops::{resize, with_new_ids};

use super::{change, describe, look};

/// Space between neighboring artboards.
const GAP: f32 = 80.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Add {
    artboards: Vec<BoardSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Update {
    updates: Vec<BoardSpec>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct BoardSpec {
    id: Option<Id>,
    name: Option<String>,
    x: Option<f32>,
    y: Option<f32>,
    width: Option<f32>,
    height: Option<f32>,
    background: Option<String>,
    visible_height: Option<f32>,
}

fn background(document: &Document, text: &str) -> Result<Option<Color>, String> {
    if text == "none" {
        return Ok(None);
    }
    look::color(document, text).map(|(color, _)| Some(color))
}

/// Where the next artboard goes: to the right of all others.
fn free_place(document: &Document) -> [f32; 2] {
    let boards = document.artboards.iter().map(|board| board.bounds);
    let right = boards.clone().map(|bounds| bounds.right()).reduce(f32::max);
    let top = boards.map(|bounds| bounds.y).reduce(f32::min);
    [right.map_or(0.0, |right| right + GAP), top.unwrap_or(0.0)]
}

pub fn add(editor: &mut Editor, args: Add) -> Result<Value, String> {
    let ids = change(editor, |document| {
        let mut ids = Vec::new();
        for spec in &args.artboards {
            if spec.id.is_some() {
                return Err("new artboards get their id by themselves".into());
            }
            let size = spec.width.zip(spec.height);
            let (width, height) = size.ok_or("a new artboard needs width and height")?;
            let [x, y] = free_place(document);
            let bounds = Bounds::new(spec.x.unwrap_or(x), spec.y.unwrap_or(y), width, height);
            let name = spec.name.as_deref().unwrap_or("Artboard");
            let id = document.add_artboard(name, bounds);
            apply(document, id, spec)?;
            ids.push(id);
        }
        Ok(ids)
    })?;
    Ok(described(editor, &ids))
}

pub fn update(editor: &mut Editor, args: Update) -> Result<Value, String> {
    let ids = change(editor, |document| {
        let mut ids = Vec::new();
        for spec in &args.updates {
            let id = spec.id.ok_or("every update needs an id")?;
            let old = document.board(id);
            let old = old.ok_or_else(|| format!("there is no artboard with the id {id}"))?;
            let bounds = Bounds::new(
                spec.x.unwrap_or(old.bounds.x),
                spec.y.unwrap_or(old.bounds.y),
                spec.width.unwrap_or(old.bounds.width),
                spec.height.unwrap_or(old.bounds.height),
            );
            resize::set_board_bounds(document, id, bounds);
            apply(document, id, spec)?;
            ids.push(id);
        }
        Ok(ids)
    })?;
    Ok(described(editor, &ids))
}

fn apply(document: &mut Document, id: Id, spec: &BoardSpec) -> Result<(), String> {
    let color = spec.background.as_deref();
    let color = color.map(|text| background(document, text)).transpose()?;
    let Some(board) = document.board_mut(id) else {
        return Ok(());
    };
    if let Some(name) = &spec.name {
        board.name.clone_from(name);
    }
    board.background = color.unwrap_or(board.background);
    board.viewport = spec.visible_height.or(board.viewport);
    Ok(())
}

fn described(editor: &Editor, ids: &[Id]) -> Value {
    let document = editor.document();
    let boards = ids.iter().filter_map(|id| document.board(*id));
    let boards: Vec<Value> = boards.map(|b| describe::board(document, b)).collect();
    json!(boards)
}

/// Copies an artboard with everything on it, but without its links.
pub fn copy(document: &mut Document, id: Id) -> Option<Id> {
    let source = document.artboards.iter().find(|board| board.id == id)?;
    let mut board = Artboard::clone(source);
    [board.bounds.x, board.bounds.y] = free_place(document);
    board.id = document.allocate_id();
    for node in &mut board.nodes {
        *node = Arc::new(with_new_ids(document, node));
    }
    let id = board.id;
    document.artboards.push(Arc::new(board));
    Some(id)
}
