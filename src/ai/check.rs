//! Tests the connection the way another program uses it: starts `oxanva mcp`,
//! speaks MCP with it and looks whether the call arrives in this window.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::activity::{Activity, CHECK};

const TIMEOUT: Duration = Duration::from_secs(20);
const MISSED: &str = "the test did not reach this window. If another \
    window of Oxanva is open, use the button to choose this one";

/// Runs the test, which takes a moment. Returns how many tools were offered.
pub fn run(activity: &Activity) -> Result<usize, String> {
    let program =
        std::env::current_exe().map_err(|e| format!("could not find the program file: {e}"))?;
    run_with(Command::new(program), activity)
}

fn run_with(mut command: Command, activity: &Activity) -> Result<usize, String> {
    command
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window may flash up.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut server = command
        .spawn()
        .map_err(|e| format!("the MCP server did not start: {e}"))?;
    let result = converse(&mut server);
    let details = stop(server);
    let tools = result.map_err(|error| match details {
        Some(details) => format!("{error}: {details}"),
        None => error,
    })?;
    // Without this window, the server answers from a project of its own.
    if activity.knows(CHECK) {
        Ok(tools)
    } else {
        Err(MISSED.into())
    }
}

/// Ends the server and returns the last line of what it complained about.
fn stop(mut server: Child) -> Option<String> {
    if let Err(error) = server.kill().and_then(|()| server.wait()) {
        log::warn!("the tested MCP server did not end: {error}");
        return None;
    }
    let mut text = String::new();
    if let Err(error) = server.stderr.take()?.read_to_string(&mut text) {
        log::warn!("cannot read the errors of the MCP server: {error}");
    }
    let line = text.lines().rev().find(|line| !line.trim().is_empty())?;
    Some(line.trim().to_owned())
}

fn converse(server: &mut Child) -> Result<usize, String> {
    let (Some(input), Some(output)) = (server.stdin.take(), server.stdout.take()) else {
        return Err("the MCP server did not start".into());
    };
    let (sender, lines) = channel();
    // Ends with the server, whose output closes then.
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                return;
            }
        }
    });
    talk(input, &lines, Instant::now() + TIMEOUT)
}

/// Does what a program does after its start: greets, lists the tools, uses one.
fn talk(
    mut input: impl Write,
    lines: &Receiver<String>,
    deadline: Instant,
) -> Result<usize, String> {
    let mut send = |message: Value| {
        writeln!(input, "{message}")
            .and_then(|()| input.flush())
            .map_err(|e| format!("the MCP server ended: {e}"))
    };
    let request = |id: u64, method: &str, params: Value| json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });

    let hello = json!({
        "protocolVersion": "2025-06-18",
        "capabilities": {},
        "clientInfo": { "name": CHECK, "version": env!("CARGO_PKG_VERSION") },
    });
    send(request(1, "initialize", hello))?;
    answer(lines, 1, deadline)?;
    send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))?;
    send(request(2, "tools/list", json!({})))?;
    let tools = answer(lines, 2, deadline)?;
    let count = tools["tools"].as_array().map_or(0, Vec::len);
    if count == 0 {
        return Err("the MCP server offers no tools".into());
    }
    let look = json!({ "name": "get_document", "arguments": {} });
    send(request(3, "tools/call", look))?;
    let result = answer(lines, 3, deadline)?;
    if result["isError"] == true {
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        return Err(format!("the project did not answer: {text}"));
    }
    Ok(count)
}

/// Waits for the answer to a request and skips everything else.
fn answer(lines: &Receiver<String>, id: u64, deadline: Instant) -> Result<Value, String> {
    use std::sync::mpsc::RecvTimeoutError;
    loop {
        let rest = deadline.saturating_duration_since(Instant::now());
        let line = lines.recv_timeout(rest).map_err(|error| match error {
            RecvTimeoutError::Timeout => "the MCP server did not answer in time".to_owned(),
            RecvTimeoutError::Disconnected => "the MCP server ended".to_owned(),
        })?;
        let Ok(mut message) = serde_json::from_str::<Value>(&line) else {
            return Err("the MCP server sent an unexpected answer".into());
        };
        if message["id"] != id {
            continue;
        }
        if let Some(error) = message.get("error") {
            let text = error["message"].as_str().unwrap_or_default();
            return Err(format!("the MCP server reported an error: {text}"));
        }
        return Ok(message["result"].take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::live::LiveServer;
    use crate::ai::tools::Toolbox;
    use crate::io::TestFolder;

    fn talk_to(answers: &[Value]) -> (Result<usize, String>, String) {
        let (sender, lines) = channel();
        for answer in answers {
            sender.send(answer.to_string()).unwrap();
        }
        drop(sender);
        let mut sent = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        let result = talk(&mut sent, &lines, deadline);
        (result, String::from_utf8(sent).unwrap())
    }

    #[test]
    fn a_working_server_passes() {
        let (result, sent) = talk_to(&[
            json!({ "id": 1, "result": {} }),
            json!({ "method": "notifications/message" }),
            json!({ "id": 2, "result": { "tools": [{}, {}] } }),
            json!({ "id": 3, "result": { "content": [] } }),
        ]);
        assert_eq!(result, Ok(2));
        assert_eq!(sent.lines().count(), 4);
    }

    #[test]
    fn problems_are_named() {
        let hello = json!({ "id": 1, "result": {} });
        let tools = json!({ "id": 2, "result": { "tools": [{}] } });
        let refused = json!({ "id": 1, "error": { "message": "no" } });
        let failed =
            json!({ "id": 3, "result": { "isError": true, "content": [{ "text": "busy" }] } });
        for (answers, problem) in [
            (vec![], "the MCP server ended"),
            (vec![refused], "the MCP server reported an error: no"),
            (
                vec![hello.clone(), tools, failed],
                "the project did not answer: busy",
            ),
        ] {
            assert_eq!(talk_to(&answers).0, Err(problem.to_owned()));
        }
        let empty = json!({ "id": 2, "result": { "tools": [] } });
        assert!(talk_to(&[hello, empty]).0.is_err());
    }

    /// Needs the built program:
    /// `OXANVA_EXE=<file> cargo test reaches_the_real_server -- --ignored`
    #[test]
    #[ignore = "needs OXANVA_EXE"]
    fn reaches_the_real_server() {
        let program = std::env::var_os("OXANVA_EXE").expect("OXANVA_EXE names the program");
        let folder = TestFolder::new("check");
        let command = || {
            let mut command = Command::new(&program);
            // Keeps away from the editor that may be open.
            command.env("LOCALAPPDATA", &folder.0);
            command
        };
        let activity = Activity::new(|| {});
        let closed = run_with(command(), &activity);
        assert_eq!(closed, Err(MISSED.into()));

        let file = folder.0.join("Oxanva/live.json");
        let toolbox = Toolbox::in_memory();
        let _server = LiveServer::start_at(toolbox, activity.clone(), file).unwrap();
        assert!(run_with(command(), &activity).unwrap() > 10);
        assert!(activity.active().is_empty(), "the test is no program");
    }
}
