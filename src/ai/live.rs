//! Connection between the open editor and a separate MCP process.
//!
//! The editor listens on a random local port and stores port and secret in the user's
//! data folder. Requests and answers are single JSON lines.

use crate::ai::tools::{ToolOutput, Toolbox};
use crate::ai::{data_file, write_file};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const FILE: &str = "live.json";
const MAX_REQUEST: u64 = 32 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Serialize, Deserialize)]
struct Endpoint {
    port: u16,
    token: String,
}

#[derive(Serialize, Deserialize)]
struct Request {
    token: String,
    tool: String,
    args: Value,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Response {
    Ok { text: String, png: Option<String> },
    Error(String),
}

/// 128 random bits; the standard library seeds its hashers from the operating system.
fn random_token() -> String {
    let part = || {
        std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish()
    };
    format!("{:016x}{:016x}", part(), part())
}

/// Accepts tool calls while the editor is open.
pub struct LiveServer {
    token: String,
    port: u16,
    file: PathBuf,
    is_closed: Arc<AtomicBool>,
}

impl LiveServer {
    pub fn start(toolbox: Toolbox) -> Result<Self, String> {
        Self::start_at(toolbox, data_file(FILE)?)
    }

    fn start_at(toolbox: Toolbox, file: PathBuf) -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .map_err(|e| format!("live connection: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("live connection: {e}"))?
            .port();
        let token = random_token();
        let endpoint = serde_json::to_vec(&Endpoint {
            port,
            token: token.clone(),
        })
        .map_err(|e| e.to_string())?;
        write_file(&file, &endpoint)?;
        let secret = token.clone();
        let is_closed = Arc::new(AtomicBool::new(false));
        let closed = is_closed.clone();
        std::thread::Builder::new()
            .name("live-server".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    if closed.load(Ordering::Acquire) {
                        return;
                    }
                    let (toolbox, secret) = (toolbox.clone(), secret.clone());
                    std::thread::spawn(move || {
                        if let Err(e) = answer(stream, &secret, &toolbox) {
                            log::warn!("live connection: {e}");
                        }
                    });
                }
            })
            .map_err(|e| format!("live connection: {e}"))?;
        Ok(Self {
            token,
            port,
            file,
            is_closed,
        })
    }
}

impl Drop for LiveServer {
    fn drop(&mut self) {
        self.is_closed.store(true, Ordering::Release);
        // The thread waits for a connection and only then sees that it has to end.
        if let Err(e) = TcpStream::connect_timeout(
            &(Ipv4Addr::LOCALHOST, self.port).into(),
            Duration::from_secs(1),
        ) {
            log::warn!("live connection: {e}");
        }
        // Another editor window may have replaced the file in the meantime.
        if read_endpoint(&self.file).is_some_and(|e| e.token == self.token)
            && let Err(e) = std::fs::remove_file(&self.file)
        {
            log::warn!("live connection: {e}");
        }
    }
}

fn answer(stream: TcpStream, secret: &str, toolbox: &Toolbox) -> std::io::Result<()> {
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let mut line = String::new();
    BufReader::new((&stream).take(MAX_REQUEST)).read_line(&mut line)?;
    let response = match serde_json::from_str::<Request>(&line) {
        Ok(request) if request.token == secret => {
            match toolbox.call_offered(&request.tool, request.args) {
                Ok(out) => Response::Ok {
                    text: out.text,
                    png: out.png.map(|p| BASE64_STANDARD.encode(p)),
                },
                Err(e) => Response::Error(e),
            }
        }
        Ok(_) => Response::Error("wrong token".into()),
        Err(e) => Response::Error(format!("invalid request: {e}")),
    };
    let mut bytes = serde_json::to_vec(&response)?;
    bytes.push(b'\n');
    (&stream).write_all(&bytes)
}

fn read_endpoint(file: &Path) -> Option<Endpoint> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

/// Runs a tool in the open editor. `None` when no editor is running.
pub fn call_editor(tool: &str, args: &Value) -> Option<Result<ToolOutput, String>> {
    call_at(&data_file(FILE).ok()?, tool, args)
}

fn call_at(file: &Path, tool: &str, args: &Value) -> Option<Result<ToolOutput, String>> {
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
mod tests {
    use serde_json::json;

    use super::*;
    use crate::io::TestFolder;

    #[test]
    fn a_program_works_in_the_open_window() {
        let folder = TestFolder::new("live");
        let file = folder.0.join(FILE);
        let args = json!({ "artboards": [{ "name": "Home", "width": 100, "height": 50 }] });
        assert!(
            call_at(&file, "get_document", &json!({})).is_none(),
            "nothing is open"
        );

        let toolbox = Toolbox::in_memory();
        let server = LiveServer::start_at(toolbox.clone(), file.clone()).unwrap();
        let call = |tool: &str, args: &Value| call_at(&file, tool, args).unwrap();
        call("add_artboards", &args).unwrap();
        assert_eq!(toolbox.document().artboards[0].name, "Home");
        let picture = call("render_preview", &json!({})).unwrap().png.unwrap();
        assert!(picture.starts_with(b"\x89PNG"));
        let saving = json!({ "path": folder.0.join("x.rxd") });
        assert!(
            call("save_project", &saving)
                .unwrap_err()
                .contains("only the user")
        );

        let mut endpoint = read_endpoint(&file).unwrap();
        endpoint.token.push('x');
        let real = std::fs::read(&file).unwrap();
        std::fs::write(&file, serde_json::to_vec(&endpoint).unwrap()).unwrap();
        assert_eq!(call("undo", &json!({})), Err("wrong token".into()));
        std::fs::write(&file, real).unwrap();
        drop(server);
        assert!(!file.exists());
    }
}
