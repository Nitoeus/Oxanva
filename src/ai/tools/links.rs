//! Interactions of the prototype.

use eframe::egui::Key;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::editor::Editor;
use crate::model::{Action, Document, GamepadButton, Id, Link, NodeKind, Transition, Trigger};

use super::change;
use super::spec::state;

const DURATION: u32 = 250;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Add {
    #[serde(default)]
    links: Vec<LinkSpec>,
    /// The artboard that the prototype opens with.
    start: Option<Id>,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TriggerKind {
    #[default]
    Click,
    Hover,
    Key,
    Gamepad,
    After,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ActionKind {
    #[default]
    Navigate,
    Overlay,
    Back,
    SetState,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LinkSpec {
    source: Id,
    #[serde(default)]
    trigger: TriggerKind,
    key: Option<String>,
    button: Option<GamepadButton>,
    delay_ms: Option<u32>,
    #[serde(default)]
    action: ActionKind,
    target: Option<Id>,
    state: Option<String>,
    transition: Option<Transition>,
    duration_ms: Option<u32>,
}

impl LinkSpec {
    fn trigger(&self) -> Result<Trigger, String> {
        Ok(match self.trigger {
            TriggerKind::Click => Trigger::Click,
            TriggerKind::Hover => Trigger::Hover,
            TriggerKind::Key => {
                let name = self.key.as_deref().ok_or("this trigger needs a key")?;
                let key = Key::from_name(name);
                let key = key.ok_or_else(|| format!("there is no key named '{name}'"))?;
                Trigger::Key(key.name().to_owned())
            }
            TriggerKind::Gamepad => {
                Trigger::Gamepad(self.button.ok_or("this trigger needs a button")?)
            }
            TriggerKind::After => Trigger::After(self.delay_ms.unwrap_or(1000)),
        })
    }

    fn action(&self, document: &Document) -> Result<Action, String> {
        let target = || {
            let target = self.target.ok_or("this action needs a target artboard")?;
            let mut boards = document.artboards.iter();
            if boards.any(|board| board.id == target) {
                Ok(target)
            } else {
                Err(format!("{target} is not an artboard"))
            }
        };
        Ok(match self.action {
            ActionKind::Navigate => Action::Navigate(target()?),
            ActionKind::Overlay => Action::Overlay(target()?),
            ActionKind::Back => Action::Back,
            ActionKind::SetState => {
                let node = document.node(self.source);
                let Some(NodeKind::Instance { component, .. }) = node.map(|node| &node.kind) else {
                    return Err("only instances of components have states".into());
                };
                let master = document.component(*component);
                let master = master.ok_or("the component is missing")?;
                let name = self.state.as_deref().ok_or("this action needs a state")?;
                Action::SetState(state(master, name)?)
            }
        })
    }
}

pub fn add(editor: &mut Editor, args: Add) -> Result<Value, String> {
    let ids = change(editor, |document| {
        let mut ids = Vec::new();
        for spec in &args.links {
            let board = document.board_of(spec.source);
            if !document.artboards.iter().any(|b| Some(b.id) == board) {
                return Err(format!("{} is not an item on an artboard", spec.source));
            }
            let (trigger, action) = (spec.trigger()?, spec.action(document)?);
            let id = document.allocate_id();
            document.links.push(Link {
                id,
                source: spec.source,
                trigger,
                action,
                transition: spec.transition.unwrap_or_default(),
                duration_ms: spec.duration_ms.unwrap_or(DURATION),
            });
            ids.push(id);
        }
        if let Some(start) = args.start {
            if !document.artboards.iter().any(|board| board.id == start) {
                return Err(format!("{start} is not an artboard"));
            }
            document.start = Some(start);
        }
        Ok(ids)
    })?;
    Ok(json!({ "links": ids, "start": editor.document().start }))
}
