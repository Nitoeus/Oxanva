//! Connection between the open editor and a separate MCP process.
//!
//! The editor listens on a random local port and stores port and secret in the user's
//! data folder. Requests and answers are single JSON lines.

use crate::ai::activity::{Activity, Outcome};
use crate::ai::data_file;
use crate::ai::tools::{ToolOutput, Toolbox};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

mod entry;

use entry::{Entry, read_endpoint};

const FILE: &str = "live.json";
/// In place of a tool: a program says that it is there.
const HELLO: &str = "hello";
const MAX_REQUEST: u64 = 32 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Serialize, Deserialize)]
struct Request {
    token: String,
    tool: String,
    args: Value,
    /// Name of the program behind the MCP process. Older ones do not send it.
    #[serde(default)]
    client: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Response {
    Ok { text: String, png: Option<String> },
    Error(String),
}

/// Accepts tool calls while the editor is open.
pub struct LiveServer {
    port: u16,
    entry: Arc<Entry>,
}

impl LiveServer {
    pub fn start(toolbox: Toolbox, activity: Activity) -> Result<Self, String> {
        Self::start_at(toolbox, activity, data_file(FILE)?)
    }

    pub(crate) fn start_at(
        toolbox: Toolbox,
        activity: Activity,
        file: PathBuf,
    ) -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .map_err(|e| format!("live connection: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("live connection: {e}"))?
            .port();
        let entry = Arc::new(Entry::write(file, port)?);
        let served = Arc::clone(&entry);
        let watched = Arc::clone(&entry);
        std::thread::Builder::new()
            .name("live-server".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    if served.is_closed() {
                        return;
                    }
                    let (toolbox, activity) = (toolbox.clone(), activity.clone());
                    let entry = Arc::clone(&served);
                    std::thread::spawn(move || {
                        if let Err(e) = answer(stream, entry.token(), &toolbox, &activity) {
                            log::warn!("live connection: {e}");
                        }
                    });
                }
            })
            .map_err(|e| format!("live connection: {e}"))?;
        let server = Self { port, entry };
        std::thread::Builder::new()
            .name("live-entry".into())
            .spawn(move || watched.watch())
            .map_err(|e| format!("live connection: {e}"))?;
        Ok(server)
    }

    /// Whether programs reach this window and not another one.
    pub fn is_current(&self) -> bool {
        self.entry.is_current()
    }

    /// Leads all programs to this window.
    pub fn claim(&self) -> Result<(), String> {
        self.entry.claim()
    }
}

impl Drop for LiveServer {
    fn drop(&mut self) {
        self.entry.close();
        // The thread waits for a connection and only then sees that it has to end.
        if let Err(e) = TcpStream::connect_timeout(
            &(Ipv4Addr::LOCALHOST, self.port).into(),
            Duration::from_secs(1),
        ) {
            log::warn!("live connection: {e}");
        }
        self.entry.remove();
    }
}

fn answer(
    stream: TcpStream,
    secret: &str,
    toolbox: &Toolbox,
    activity: &Activity,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let mut line = String::new();
    BufReader::new((&stream).take(MAX_REQUEST)).read_line(&mut line)?;
    let response = match serde_json::from_str::<Request>(&line) {
        Ok(request) if request.token == secret => run(request, toolbox, activity),
        Ok(_) => Response::Error("wrong token".into()),
        Err(e) => Response::Error(format!("invalid request: {e}")),
    };
    let mut bytes = serde_json::to_vec(&response)?;
    bytes.push(b'\n');
    (&stream).write_all(&bytes)
}

fn run(request: Request, toolbox: &Toolbox, activity: &Activity) -> Response {
    let Request {
        tool, args, client, ..
    } = request;
    if tool == HELLO {
        activity.hello(&client);
        return Response::Ok {
            text: String::new(),
            png: None,
        };
    }
    activity.step(&client, &tool, Outcome::Running);
    let result = toolbox.for_client(&client).call_offered(&tool, args);
    let outcome = if result.is_ok() {
        Outcome::Done
    } else {
        Outcome::Failed
    };
    activity.step(&client, &tool, outcome);
    match result {
        Ok(out) => Response::Ok {
            text: out.text,
            png: out.png.map(|p| BASE64_STANDARD.encode(p)),
        },
        Err(e) => Response::Error(e),
    }
}

/// Runs a tool in the open editor for a program. `None` when no editor is running.
pub fn call_editor(client: &str, tool: &str, args: &Value) -> Option<Result<ToolOutput, String>> {
    call_at(&data_file(FILE).ok()?, client, tool, args)
}

/// Tells the open editor, if there is one, that a program is connected.
pub fn greet_editor(client: &str) {
    if let Some(Err(e)) = call_editor(client, HELLO, &Value::Null) {
        log::debug!("the editor does not know greetings: {e}");
    }
}

fn call_at(
    file: &Path,
    client: &str,
    tool: &str,
    args: &Value,
) -> Option<Result<ToolOutput, String>> {
    let endpoint = read_endpoint(file)?;
    let address = (Ipv4Addr::LOCALHOST, endpoint.port).into();
    // A refused connection means that the file is left over from a crash.
    let stream = TcpStream::connect_timeout(&address, Duration::from_secs(2)).ok()?;
    Some(exchange(
        &stream,
        Request {
            token: endpoint.token,
            tool: tool.into(),
            args: args.clone(),
            client: client.into(),
        },
    ))
}

fn exchange(mut stream: &TcpStream, request: Request) -> Result<ToolOutput, String> {
    let fail = |e: &dyn std::fmt::Display| format!("the editor did not answer: {e}");
    stream
        .set_read_timeout(Some(TIMEOUT))
        .map_err(|e| fail(&e))?;
    let mut bytes = serde_json::to_vec(&request).map_err(|e| fail(&e))?;
    bytes.push(b'\n');
    stream.write_all(&bytes).map_err(|e| fail(&e))?;
    let mut line = String::new();
    BufReader::new(stream)
        .read_line(&mut line)
        .map_err(|e| fail(&e))?;
    match serde_json::from_str(&line).map_err(|e| fail(&e))? {
        Response::Ok { text, png } => {
            let png = png
                .map(|p| BASE64_STANDARD.decode(p))
                .transpose()
                .map_err(|e| fail(&e))?;
            Ok(ToolOutput { text, png })
        }
        Response::Error(e) => Err(e),
    }
}

#[cfg(test)]
mod tests;
