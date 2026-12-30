//! Chat inside the editor. The user chooses which AI answers; all of them get the same
//! design tools.

mod claude;
mod compatible;
mod dialect;
mod providers;

pub use compatible::list_models;
pub use providers::{AiSettings, Protocol, Provider, prepare_key_file};

use crate::ai::tools::{ToolOutput, Toolbox, is_offered};
use claude::Claude;
use compatible::Compatible;
use serde_json::Value;
use std::sync::mpsc::{Receiver, Sender};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

const MAX_TURNS: usize = 40;
const TOO_LONG: &str = "the answer became too long; ask for a smaller step";

const SYSTEM: &str = "You are the design assistant inside Oxanva, a program for designing interfaces of games, \
websites and mobile apps. You work on the project the user has open; they see every change live and can undo or edit it \
by hand. Call get_document first, and get_nodes before you change something that exists. Build screens from simple, \
clearly named items, group what belongs together, use stacks for rows and lists, palette colors for colors that repeat \
and components for parts that repeat. Set anchors so that screens still fit when their size changes. Keep even spacing, clear hierarchy and readable contrast. Put new artboards next to \
existing ones unless asked otherwise. Check your work with render_preview and fix what overlaps, is cut off or looks \
wrong. Only change what the user asked for. Answer in the user's language, in one to three short sentences without \
technical details.";

fn turn_limit() -> String {
    format!("stopped after {MAX_TURNS} steps; write \"continue\" to go on")
}

#[derive(Clone, Debug, PartialEq)]
pub enum ChatEvent {
    Text(String),
    /// A tool is running; the name is a key such as `add_nodes`.
    Tool(String),
    Done,
    Failed(String),
}

/// An AI with the conversation so far.
trait Engine {
    /// Answers one message. It can be dropped at any time to stop.
    async fn answer(&mut self, prompt: String, link: &mut Link) -> Result<(), String>;
}

/// What an answer can do in the editor.
struct Link {
    toolbox: Toolbox,
    events: Sender<ChatEvent>,
    notify: Box<dyn Fn() + Send>,
}

impl Link {
    fn emit(&self, event: ChatEvent) {
        // The receiver is gone when the window closes; the thread ends right after.
        let _ = self.events.send(event);
        (self.notify)();
    }

    /// Only runs tools that were offered. A model could make up a call that writes files.
    fn run_tool(&mut self, name: &str, args: Value) -> Result<ToolOutput, String> {
        if !is_offered(name) {
            return Err(format!("unknown tool '{name}'"));
        }
        self.emit(ChatEvent::Tool(name.into()));
        self.toolbox.call_offered(name, args)
    }
}

enum Command {
    Prompt(String),
    Stop,
}

/// A conversation that runs on its own thread. Dropping it ends the thread.
pub struct Chat {
    prompts: UnboundedSender<Command>,
    pub events: Receiver<ChatEvent>,
}

impl Chat {
    pub fn start(
        provider: Provider,
        toolbox: Toolbox,
        notify: impl Fn() + Send + 'static,
    ) -> Result<Self, String> {
        match provider.protocol {
            Protocol::Claude => Self::with_client(claude::client(provider.key())?, toolbox, notify),
            _ => Self::with_engine(Compatible::new(provider)?, toolbox, notify),
        }
    }

    pub fn with_client(
        client: anthropic::Client,
        toolbox: Toolbox,
        notify: impl Fn() + Send + 'static,
    ) -> Result<Self, String> {
        Self::with_engine(Claude::new(client), toolbox, notify)
    }

    fn with_engine(
        engine: impl Engine + Send + 'static,
        toolbox: Toolbox,
        notify: impl Fn() + Send + 'static,
    ) -> Result<Self, String> {
        let (prompts, commands) = tokio::sync::mpsc::unbounded_channel();
        let (sender, events) = std::sync::mpsc::channel();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        std::thread::Builder::new()
            .name("ai-chat".into())
            .spawn(move || {
                let link = Link {
                    toolbox,
                    events: sender,
                    notify: Box::new(notify),
                };
                runtime.block_on(run(engine, link, commands));
            })
            .map_err(|e| format!("could not start the chat: {e}"))?;
        Ok(Self { prompts, events })
    }

    pub fn send(&self, prompt: &str) -> Result<(), String> {
        self.prompts
            .send(Command::Prompt(prompt.into()))
            .map_err(|_| "the chat has ended".into())
    }

    /// Stops the running answer. Finished edits stay and can be undone.
    pub fn stop(&self) {
        // A chat that already ended has nothing to stop.
        let _ = self.prompts.send(Command::Stop);
    }
}

async fn run(mut engine: impl Engine, mut link: Link, mut commands: UnboundedReceiver<Command>) {
    while let Some(command) = commands.recv().await {
        let Command::Prompt(prompt) = command else {
            continue;
        };
        let result = tokio::select! {
            result = engine.answer(prompt, &mut link) => result,
            () = stopped(&mut commands) => Ok(()),
        };
        link.emit(match result {
            Ok(()) => ChatEvent::Done,
            Err(e) => ChatEvent::Failed(e),
        });
    }
}

async fn stopped(commands: &mut UnboundedReceiver<Command>) {
    // Prompts sent while an answer runs are blocked in the interface, so they can be skipped.
    while let Some(command) = commands.recv().await {
        if matches!(command, Command::Stop) {
            return;
        }
    }
}
