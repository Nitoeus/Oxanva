//! Adding, changing and arranging items.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::editor::Editor;
use crate::model::{Document, Id, Node};
use crate::ops::{self, components, group};

use super::spec::{NodeSpec, build};
use super::{boards, change, describe};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Add {
    /// An artboard or a group; the current artboard if missing.
    parent: Option<Id>,
    nodes: Vec<NodeSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Update {
    updates: Vec<NodeSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ids {
    ids: Vec<Id>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Duplicate {
    ids: Vec<Id>,
    offset: Option<[f32; 2]>,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum GroupKind {
    #[default]
    Group,
    Stack,
    Mask,
    Scroll,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    ids: Vec<Id>,
    #[serde(default)]
    kind: GroupKind,
    name: Option<String>,
}

fn unknown(id: Id) -> String {
    format!("there is no item with the id {id}")
}

fn check_nodes(document: &Document, ids: &[Id]) -> Result<(), String> {
    let mut ids = ids.iter();
    match ids.find(|id| document.node(**id).is_none()) {
        Some(id) => Err(unknown(*id)),
        None => Ok(()),
    }
}

fn summaries(editor: &Editor, ids: &[Id]) -> Value {
    let document = editor.document();
    ids.iter()
        .map(|id| describe::summary(document, *id))
        .collect()
}

pub fn add(editor: &mut Editor, args: Add) -> Result<Value, String> {
    let parent = args.parent.or(editor.board_id());
    let parent = parent.ok_or("there is no artboard yet; use add_artboards first")?;
    let ids = change(editor, |document| {
        if document.children(parent).is_none() {
            return Err(format!("{parent} is neither an artboard nor a group"));
        }
        let board = document.board_of(parent).unwrap_or(parent);
        let mut ids = Vec::new();
        for spec in &args.nodes {
            let node = build(spec, document, board)?;
            ids.push(node.id);
            document.push(parent, node);
        }
        Ok(ids)
    })?;
    Ok(summaries(editor, &ids))
}

pub fn update(editor: &mut Editor, args: Update) -> Result<Value, String> {
    let ids = change(editor, |document| {
        let mut ids = Vec::new();
        for spec in &args.updates {
            let id = spec.id.ok_or("every update needs an id")?;
            update_one(document, id, spec)?;
            ids.push(id);
        }
        Ok(ids)
    })?;
    Ok(summaries(editor, &ids))
}

fn update_one(document: &mut Document, id: Id, spec: &NodeSpec) -> Result<(), String> {
    if spec.kind.is_some() || !spec.children.is_empty() {
        return Err("type and children cannot be changed; add new items instead".into());
    }
    if spec.parent.is_some() || spec.index.is_some() {
        let parent = spec.parent.or(document.container_of(id));
        let parent = parent.ok_or_else(|| unknown(id))?;
        let index = spec.index.unwrap_or(usize::MAX);
        if document.node(id).is_none() || !components::move_into(document, id, parent, index) {
            return Err(format!("{id} cannot be moved into {parent}"));
        }
    }
    let mut node = Node::clone(document.node(id).ok_or_else(|| unknown(id))?);
    spec.apply(document, &mut node)
        .map_err(|error| format!("{}: {error}", node.name))?;
    if let Some(place) = document.node_mut(id) {
        *place = node;
    }
    Ok(())
}

pub fn delete(editor: &mut Editor, args: &Ids) -> Result<Value, String> {
    change(editor, |document| {
        for id in &args.ids {
            delete_one(document, *id)?;
        }
        Ok(())
    })?;
    Ok(json!("deleted"))
}

fn delete_one(document: &mut Document, id: Id) -> Result<(), String> {
    let count = |document: &Document| {
        document.artboards.len() + document.links.len() + document.colors.len()
    };
    if document.remove(id).is_some() {
        return Ok(());
    }
    if document.component(id).is_some() {
        components::delete(document, id);
        return Ok(());
    }
    let state = document.components.iter().find_map(|component| {
        let mut states = component.states.iter();
        let entry = states.find(|entry| entry.board.id == id)?;
        Some((component.id, entry.state))
    });
    if let Some((component, state)) = state {
        components::remove_state(document, component, state);
        return match document.board(id) {
            Some(_) => Err("the default state stays; delete the component instead".into()),
            None => Ok(()),
        };
    }
    let before = count(document);
    document.artboards.retain(|board| board.id != id);
    document.links.retain(|link| link.id != id);
    document.colors.retain(|color| color.id != id);
    if count(document) == before {
        return Err(format!("nothing has the id {id}"));
    }
    Ok(())
}

pub fn duplicate(editor: &mut Editor, args: &Duplicate) -> Result<Value, String> {
    let offset = args.offset.unwrap_or([0.0; 2]);
    let (copies, copied_boards) = change(editor, |document| {
        let is_board = |id: &Id| document.artboards.iter().any(|board| board.id == *id);
        let (boards, nodes): (Vec<Id>, Vec<Id>) = args.ids.iter().partition(|id| is_board(id));
        check_nodes(document, &nodes)?;
        let copies = ops::duplicate(document, &nodes, offset);
        let boards = boards
            .into_iter()
            .filter_map(|id| boards::copy(document, id));
        let boards: Vec<Id> = boards.collect();
        Ok((copies, boards))
    })?;
    let document = Arc::clone(editor.document());
    let copied = copied_boards.iter().filter_map(|id| {
        let board = document.board(*id)?;
        let mut result = describe::board(&document, board);
        let children = board
            .nodes
            .iter()
            .map(|node| describe::summary(&document, node.id));
        result["children"] = children.collect();
        Some(result)
    });
    let copied: Vec<Value> = copied.collect();
    Ok(json!({ "artboards": copied, "nodes": summaries(editor, &copies) }))
}

pub fn group(editor: &mut Editor, args: &Group) -> Result<Value, String> {
    let id = change(editor, |document| {
        check_nodes(document, &args.ids)?;
        let id = match args.kind {
            GroupKind::Group => group::group(document, &args.ids),
            GroupKind::Stack => group::stack(document, &args.ids),
            GroupKind::Mask => group::mask(document, &args.ids),
            GroupKind::Scroll => group::scroll_area(document, &args.ids),
        };
        let id = id.ok_or("these items cannot be grouped")?;
        if let (Some(name), Some(node)) = (&args.name, document.node_mut(id)) {
            node.name.clone_from(name);
        }
        Ok(id)
    })?;
    Ok(describe::summary(editor.document(), id))
}

pub fn ungroup(editor: &mut Editor, args: &Ids) -> Result<Value, String> {
    let ids = change(editor, |document| {
        check_nodes(document, &args.ids)?;
        Ok(group::ungroup(document, &args.ids))
    })?;
    if ids.is_empty() {
        return Err("none of these is a group".into());
    }
    Ok(summaries(editor, &ids))
}
