//! What an AI can do with a project.

mod boards;
mod components;
mod describe;
mod edit;
mod files;
mod links;
mod look;
mod preview;
mod schema;
mod spec;

pub use schema::{definitions, is_offered};

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::editor::{Command, Editor};
use crate::model::Document;

use preview::Picture;

/// How long the window may take to start with a request. It is blocked while a
/// file dialog is open.
const PATIENCE: Duration = Duration::from_secs(40);
/// Long enough for a request that starts at the last moment.
const TIMEOUT: Duration = Duration::from_secs(55);

/// What a tool returns to the model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolOutput {
    pub text: String,
    pub png: Option<Vec<u8>>,
}

/// The result of a tool. Pictures are drawn later, away from the window.
enum Answer {
    Text(String),
    Picture(Picture),
}

impl Answer {
    fn json(value: &Value) -> Self {
        Self::Text(value.to_string())
    }

    fn finish(self) -> Result<ToolOutput, String> {
        match self {
            Self::Text(text) => Ok(ToolOutput { text, png: None }),
            Self::Picture(picture) => picture.draw(),
        }
    }
}

/// A tool call that waits for the window.
pub struct Request {
    tool: String,
    args: Value,
    reply: Sender<Result<Answer, String>>,
    deadline: Instant,
    client: Option<String>,
}

impl Request {
    /// The connected program that asks. `None` for the chat in the window.
    pub fn client(&self) -> Option<&str> {
        self.client.as_deref()
    }

    /// Runs the tool unless nobody waits for the result any more.
    pub fn answer(self, editor: &mut Editor) {
        if Instant::now() < self.deadline
            && self.reply.send(run(editor, &self.tool, self.args)).is_err()
        {
            log::warn!("the result of {} came too late", self.tool);
        }
    }
}

type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone)]
enum Host {
    /// The project in the window, which belongs to another thread.
    Window(Sender<Request>, Wake),
    /// A project without a window.
    Memory(Arc<Mutex<Editor>>),
}

/// Runs tool calls against a project.
#[derive(Clone)]
pub struct Toolbox {
    host: Host,
    client: Option<String>,
}

impl Toolbox {
    /// Passes calls on to whoever holds the receiver. `wake` tells them.
    pub fn for_window(wake: impl Fn() + Send + Sync + 'static) -> (Self, Receiver<Request>) {
        let (sender, receiver) = mpsc::channel();
        (Self::new(Host::Window(sender, Arc::new(wake))), receiver)
    }

    pub fn in_memory() -> Self {
        let editor = Editor::new(Document::new("Untitled"), None);
        Self::new(Host::Memory(Arc::new(Mutex::new(editor))))
    }

    fn new(host: Host) -> Self {
        Self { host, client: None }
    }

    /// The same tools, used by a connected program.
    pub fn for_client(&self, name: &str) -> Self {
        Self {
            host: self.host.clone(),
            client: Some(name.to_owned()),
        }
    }

    /// Like `call`, but never reads or writes files.
    pub fn call_offered(&self, tool: &str, args: Value) -> Result<ToolOutput, String> {
        if definitions().iter().any(|d| d.name == tool && d.uses_files) {
            return Err(
                "the project is open in the window, where only the user opens and saves files"
                    .into(),
            );
        }
        self.call(tool, args)
    }

    pub fn call(&self, tool: &str, args: Value) -> Result<ToolOutput, String> {
        let answer = match &self.host {
            Host::Memory(editor) => {
                // An edit replaces the document in one step, so a panic leaves
                // nothing half done.
                let mut editor = editor
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                run(&mut editor, tool, args)
            }
            Host::Window(requests, wake) => {
                let (reply, result) = mpsc::channel();
                let request = Request {
                    tool: tool.to_owned(),
                    args,
                    reply,
                    deadline: Instant::now() + PATIENCE,
                    client: self.client.clone(),
                };
                requests
                    .send(request)
                    .map_err(|_| "the window was closed".to_owned())?;
                wake();
                result
                    .recv_timeout(TIMEOUT)
                    .map_err(|_| "the window is busy; try again".to_owned())?
            }
        };
        answer?.finish()
    }

    #[cfg(test)]
    pub fn document(&self) -> Arc<Document> {
        match &self.host {
            Host::Memory(editor) => Arc::clone(editor.lock().unwrap().document()),
            Host::Window(..) => panic!("the window has the document"),
        }
    }
}

fn run(editor: &mut Editor, tool: &str, args: Value) -> Result<Answer, String> {
    let result = match tool {
        "get_document" => describe::document(editor),
        "get_nodes" => describe::nodes(editor.document(), &parse(args)?)?,
        "add_artboards" => boards::add(editor, parse(args)?)?,
        "update_artboards" => boards::update(editor, parse(args)?)?,
        "add_nodes" => edit::add(editor, parse(args)?)?,
        "update_nodes" => edit::update(editor, parse(args)?)?,
        "delete_items" => edit::delete(editor, &parse(args)?)?,
        "duplicate" => edit::duplicate(editor, &parse(args)?)?,
        "group_nodes" => edit::group(editor, &parse(args)?)?,
        "ungroup" => edit::ungroup(editor, &parse(args)?)?,
        "create_component" => components::create(editor, &parse(args)?)?,
        "add_component_state" => components::add_state(editor, &parse(args)?)?,
        "set_colors" => components::set_colors(editor, parse(args)?)?,
        "add_links" => links::add(editor, parse(args)?)?,
        "undo" => {
            if !editor.can_undo() {
                return Err("there is nothing to undo".into());
            }
            editor.run(Command::Undo);
            json!("undone")
        }
        "render_preview" => return preview::prepare(editor, &parse(args)?).map(Answer::Picture),
        "new_project" => files::new(editor, &parse(args)?)?,
        "open_project" => files::open(editor, &parse(args)?)?,
        "save_project" => files::save(editor, &parse(args)?)?,
        _ => return Err(format!("unknown tool '{tool}'")),
    };
    Ok(Answer::json(&result))
}

fn parse<T: DeserializeOwned>(args: Value) -> Result<T, String> {
    let args = if args.is_null() { json!({}) } else { args };
    serde_json::from_value(args).map_err(|error| format!("invalid arguments: {error}"))
}

/// Changes the document as one undo step, or not at all if something fails.
fn change<T>(
    editor: &mut Editor,
    edit: impl FnOnce(&mut Document) -> Result<T, String>,
) -> Result<T, String> {
    let mut next = Document::clone(editor.document());
    let result = edit(&mut next)?;
    next.check_loaded()?;
    editor.edit(|document| *document = next);
    Ok(result)
}

#[cfg(test)]
mod tests;
