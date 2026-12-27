//! Components with their states, and the palette.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::editor::Editor;
use crate::model::{Id, NamedColor, NodeKind, State};
use crate::ops::components;

use super::{change, describe, look};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Create {
    ids: Vec<Id>,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddState {
    component: Id,
    state: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetColors {
    colors: Vec<ColorSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ColorSpec {
    name: String,
    color: String,
}

pub fn create(editor: &mut Editor, args: &Create) -> Result<Value, String> {
    let (instance, component) = change(editor, |document| {
        let mut ids = args.ids.iter().filter_map(|id| document.board_of(*id));
        let is_master = |board: Id| !document.artboards.iter().any(|b| b.id == board);
        if ids.any(is_master) {
            return Err("a component cannot be made from parts of another one".into());
        }
        let instance = components::create(document, &args.ids);
        let instance = instance.ok_or("there are no items with these ids")?;
        let node = document.node_mut(instance).ok_or("the item is gone")?;
        let NodeKind::Instance { component, .. } = node.kind else {
            return Err("the item could not become a component".into());
        };
        if let Some(name) = &args.name {
            node.name.clone_from(name);
            let mut entries = document.components.iter_mut();
            if let Some(entry) = entries.find(|entry| entry.id == component) {
                Arc::make_mut(entry).name.clone_from(name);
            }
        }
        Ok((instance, component))
    })?;
    let document = editor.document();
    let component = document.component(component);
    Ok(json!({
        "instance": instance,
        "component": component.map(|component| describe::component(component)),
    }))
}

/// The new state starts as a copy of the default one.
pub fn add_state(editor: &mut Editor, args: &AddState) -> Result<Value, String> {
    let board = change(editor, |document| {
        let state = match args.state.as_str() {
            "hover" => Some(State::Hover),
            "pressed" => Some(State::Pressed),
            "disabled" => Some(State::Disabled),
            _ => None,
        };
        let entry = document.component(args.component);
        let entry = entry.ok_or("there is no such component")?;
        let mut names = entry
            .states
            .iter()
            .filter_map(|state| state.name.as_deref());
        let is_known = args.state == "default" || names.any(|name| name == args.state);
        let board = match state {
            _ if is_known => None,
            Some(state) => components::add_state(document, args.component, state),
            None => components::add_variant(document, args.component, &args.state),
        };
        board.ok_or_else(|| "the component already has this state".to_owned())
    })?;
    let document = editor.document();
    let nodes = document.board(board).into_iter().flat_map(|b| &b.nodes);
    let nodes: Vec<Value> = nodes.map(|n| describe::summary(document, n.id)).collect();
    Ok(json!({ "artboard": board, "children": nodes }))
}

/// Adds palette colors or changes those with the same name.
pub fn set_colors(editor: &mut Editor, args: SetColors) -> Result<Value, String> {
    change(editor, |document| {
        for spec in args.colors {
            let (color, _) = look::color(document, &spec.color)?;
            let wanted = spec.name.to_lowercase();
            let mut colors = document.colors.iter_mut();
            let known = colors.find(|color| color.name.to_lowercase() == wanted);
            if let Some(known) = known {
                known.color = color;
                continue;
            }
            if spec.name.trim().is_empty() || spec.name.starts_with('#') || wanted == "none" {
                return Err(format!("'{}' is not a usable name", spec.name));
            }
            let id = document.allocate_id();
            let name = spec.name;
            document.colors.push(NamedColor { id, name, color });
        }
        Ok(())
    })?;
    let colors = editor.document().colors.iter();
    let colors = colors.map(|color| {
        json!({
            "id": color.id, "name": color.name, "color": look::color_text(color.color),
        })
    });
    Ok(colors.collect())
}
