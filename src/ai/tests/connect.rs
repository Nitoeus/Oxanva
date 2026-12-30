//! Changes settings of other programs in a temporary folder.

use crate::ai::connect::{Program, State, program_name, programs, snippet};
use crate::io::TestFolder;
use serde_json::{Value, json};
use std::path::Path;

fn find(home: &Path, name: &str) -> Program {
    programs(home, &home.join("roaming"), |_| None)
        .into_iter()
        .find(|p| p.name == name)
        .unwrap()
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn connects_every_program() {
    let folder = TestFolder::new("connect-all");
    let home = folder.0.clone();
    let all = programs(&home, &home.join("roaming"), |_| None);
    assert!(all.iter().all(|p| p.state() == Ok(State::NotInstalled)));
    for program in &all {
        program.connect().unwrap();
    }
    for program in programs(&home, &home.join("roaming"), |_| None) {
        assert_eq!(program.state(), Ok(State::On), "{}", program.name);
        program.disconnect().unwrap();
        assert_eq!(program.state(), Ok(State::Off), "{}", program.name);
    }
}

#[test]
fn keeps_other_json_settings() {
    let folder = TestFolder::new("connect-json");
    let home = folder.0.clone();
    let file = home.join(".claude.json");
    let old = r#"{"zoo":1.5,"mcpServers":{"other":{"command":"x"},"oxanva":{"command":"C:\\old.exe","env":{"A":"b"}}},"apple":[]}"#;
    write(&file, old);
    let program = find(&home, "Claude Code");
    assert_eq!(program.state(), Ok(State::Elsewhere));
    program.connect().unwrap();
    assert_eq!(program.state(), Ok(State::On));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.find("zoo") < text.find("apple"), "the order stays");
    let new: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(new["mcpServers"]["other"], json!({ "command": "x" }));
    assert_eq!(new["mcpServers"]["oxanva"]["env"]["A"], "b");
    assert_eq!(new["mcpServers"]["oxanva"]["args"], json!(["mcp"]));
    assert_eq!(
        std::fs::read_to_string(home.join(".claude.json.oxanva-backup")).unwrap(),
        old
    );
}

#[test]
fn leaves_unknown_files_alone() {
    let folder = TestFolder::new("connect-unknown");
    let home = folder.0.clone();
    let file = home.join(".gemini/settings.json");
    for text in ["{ // comment\n}", "[]", "{\"mcpServers\": 3}"] {
        write(&file, text);
        assert!(find(&home, "Gemini CLI").connect().is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    }
    // Antigravity creates an empty file.
    let file = home.join(".gemini/config/mcp_config.json");
    write(&file, "");
    let program = find(&home, "Google Antigravity");
    assert_eq!(program.state(), Ok(State::Off));
    program.connect().unwrap();
    assert_eq!(program.state(), Ok(State::On));
}

#[test]
fn keeps_other_toml_settings() {
    let folder = TestFolder::new("connect-toml");
    let home = folder.0.clone();
    let file = home.join(".codex/config.toml");
    let old = "# mine\nmodel = \"x\"\n\n[mcp_servers.oxanva]\ncommand = 'C:\\old.exe'\nargs = [\"mcp\"]\n\n\
        [mcp_servers.oxanva.env]\nA = \"b\"\n\n[mcp_servers.other]\ncommand = \"y\"\n";
    write(&file, old);
    let program = find(&home, "ChatGPT, Codex");
    assert_eq!(program.state(), Ok(State::Elsewhere));
    program.connect().unwrap();
    assert_eq!(program.state(), Ok(State::On));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.starts_with("# mine\nmodel = \"x\"\n")
            && text.contains("[mcp_servers.other]\ncommand = \"y\"")
    );
    assert_eq!(text.matches("[mcp_servers.oxanva]").count(), 1);
    program.connect().unwrap();
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        text,
        "a second time changes nothing"
    );
    program.disconnect().unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("oxanva") && text.contains("[mcp_servers.other]"));

    write(&file, "mcp_servers = { a = { command = \"b\" } }\n");
    assert!(program.connect().is_err());
}

#[test]
fn clients_are_recognized() {
    let home = Path::new("home");
    let all = programs(home, home, |_| None);
    for (client, name) in [
        ("claude-code", "Claude Code"),
        ("claude-ai", "Claude Desktop"),
        ("codex-mcp-client", "ChatGPT, Codex"),
        ("antigravity-client", "Google Antigravity"),
        ("gemini-cli-mcp-client", "Gemini CLI"),
        ("cursor-vscode", "Cursor"),
        ("Visual Studio Code", "VS Code (Copilot)"),
    ] {
        assert_eq!(program_name(client), Some(name));
        assert!(all.iter().any(|program| program.name == name), "{name}");
    }
    assert_eq!(program_name("zed"), None);
}

#[test]
fn copies_an_entry() {
    let entry: Value = serde_json::from_str(&snippet().unwrap()).unwrap();
    assert_eq!(entry["mcpServers"]["oxanva"]["args"], json!(["mcp"]));
}
