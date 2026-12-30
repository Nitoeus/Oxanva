//! The assistant, connected programs and quick access to commands.

use std::sync::mpsc::channel;
use std::thread;

use serde_json::json;

use super::*;
use crate::ai::activity::{Activity, Outcome};
use crate::ai::connect::programs;
use crate::ai::live::LiveServer;
use crate::ai::tools::Toolbox;
use crate::io::TestFolder;
use crate::ui::ai::{AiDialog, AiTab, ChatAction, StepsAction};

/// Connects programs to the window of `robot` and then to the returned one.
pub(super) fn open_two_windows(robot: &mut Robot, folder: &TestFolder) -> LiveServer {
    let open = |activity: Activity| {
        let file = folder.0.join("live.json");
        LiveServer::start_at(Toolbox::in_memory(), activity, file).unwrap()
    };
    robot.app.ai.activity.set_open(true);
    robot.app.ai.live = Some(open(robot.app.ai.activity.clone()));
    open(Activity::new(|| {}))
}

fn with_rectangle() -> Robot {
    let mut robot = Robot::with_board();
    robot.press(Modifiers::NONE, Key::R);
    robot.drag([20.0, 20.0], [80.0, 80.0]);
    robot
}

#[test]
fn an_ai_works_in_the_open_window() {
    let mut robot = Robot::new();
    robot.frame(vec![]);
    let (wake, woken) = channel();
    robot.app.ai = AiAccess::new(move || wake.send(()).unwrap());
    let toolbox = robot.app.ai.toolbox.clone();
    let call = thread::spawn(move || {
        let board = json!({ "name": "Menu", "width": 1920, "height": 1080 });
        toolbox.call_offered("add_artboards", json!({ "artboards": [board] }))
    });
    woken.recv().unwrap();
    let ctx = robot.ctx.clone();
    robot.app.answer_ai(&ctx);
    assert!(call.join().unwrap().is_ok());
    assert!(robot.app.start_dialog.is_none(), "the design is visible");
    robot.frame(vec![]);
    robot.press(Modifiers::COMMAND, Key::Z);
    assert!(robot.app.editor.document().artboards.is_empty());
}

#[test]
fn changes_of_a_program_are_undone_at_once() {
    let mut robot = with_rectangle();
    let (wake, woken) = channel();
    robot.app.ai = AiAccess::new(move || wake.send(()).unwrap());
    let texts = robot.app.strings().ai();
    let ctx = robot.ctx.clone();
    let id = robot.app.editor.single().unwrap().id;
    let before = Arc::clone(robot.app.editor.document());
    let rename = |robot: &mut Robot, name: &str| {
        let toolbox = robot.app.ai.toolbox.for_client("cursor-vscode");
        let update = json!({ "updates": [{ "id": id, "name": name }] });
        let call = thread::spawn(move || toolbox.call_offered("update_nodes", update));
        woken.recv().unwrap();
        robot.app.answer_ai(&ctx);
        assert!(call.join().unwrap().is_ok());
        robot.frame(vec![]);
    };
    rename(&mut robot, "One");
    assert_eq!(robot.app.canvas.marked(), [id]);
    rename(&mut robot, "Two");
    assert!(robot.control("Changes by Cursor: 2").is_some());
    let undo = robot.control(texts.undo_all).unwrap();
    robot.click(undo);
    assert!(Arc::ptr_eq(robot.app.editor.document(), &before));
    assert!(robot.control(texts.undo_all).is_none());

    // What the user does afterwards must not be lost with it.
    rename(&mut robot, "Three");
    assert!(robot.control(texts.undo_all).is_some());
    robot
        .app
        .editor
        .edit(|document| document.name = "Mine".into());
    assert!(robot.control(texts.undo_all).is_none());
}

#[test]
fn an_ai_waits_while_something_is_dragged() {
    let mut robot = with_rectangle();
    let (wake, woken) = channel();
    robot.app.ai = AiAccess::new(move || wake.send(()).unwrap());
    let toolbox = robot.app.ai.toolbox.clone();
    let id = robot.app.editor.single().unwrap().id;
    let from = robot.screen([50.0, 50.0]);
    robot.frame(vec![Event::PointerMoved(from)]);
    robot.frame(vec![Robot::button(from, true, Modifiers::NONE)]);
    let to = from + vec2(60.0, 0.0);
    robot.frame(vec![Event::PointerMoved(to)]);
    assert!(robot.app.canvas.is_dragging());

    let update = json!({ "updates": [{ "id": id, "name": "Card" }] });
    let call = thread::spawn(move || toolbox.call_offered("update_nodes", update));
    woken.recv().unwrap();
    let ctx = robot.ctx.clone();
    robot.app.answer_ai(&ctx);
    assert_ne!(robot.app.editor.single().unwrap().name, "Card");
    robot.frame(vec![Robot::button(to, false, Modifiers::NONE)]);
    let place = robot.selected_bounds();
    robot.app.answer_ai(&ctx);
    assert!(call.join().unwrap().is_ok());
    let node = robot.app.editor.single().unwrap();
    assert_eq!((node.name.as_str(), node.bounds), ("Card", place));
}

#[test]
fn the_assistant_tab_shows_what_is_missing() {
    let mut robot = Robot::with_board();
    let tab = robot.control("Assistant").unwrap();
    robot.click(tab);
    assert!(robot.app.left_tab == LeftTab::Assistant);
    // A service without a key, but also without a model.
    robot.app.settings.ai.provider = "ollama".to_owned();
    robot.app.settings.ai.set_model("");
    robot.frame(vec![]);
    let texts = robot.app.strings().ai();
    if robot.app.settings.ai.current().model.is_empty() {
        assert!(robot.control(texts.pick_model).is_some());
    }
    let example = robot.control(texts.example_menu).unwrap();
    robot.click(example);
    assert!(robot.control(texts.send).is_some());

    // Keys that are typed belong to the message and not to the canvas.
    let input = robot.control(texts.hint).unwrap();
    robot.click(input);
    robot.frame(vec![Event::Text("r".to_owned())]);
    robot.press(Modifiers::NONE, Key::R);
    assert_eq!(robot.app.canvas.tool(), Tool::Select);
}

#[test]
fn programs_are_connected_with_one_click() {
    let folder = TestFolder::new("dialog");
    let home = &folder.0;
    std::fs::create_dir_all(home.join(".gemini")).unwrap();
    std::fs::write(home.join(".gemini/settings.json"), "{}").unwrap();
    let mut robot = Robot::with_board();
    let found = programs(home, &home.join("roaming"), |_| None);
    robot.app.ai_dialog = Some(AiDialog::with_programs(AiTab::Programs, found));
    robot.frame(vec![]);
    let button = robot.control("Gemini CLI: Connect").unwrap();
    robot.click(button);
    let saved = std::fs::read_to_string(home.join(".gemini/settings.json")).unwrap();
    assert!(saved.contains("oxanva") && saved.contains("mcp"), "{saved}");
    let texts = robot.app.strings().ai();
    assert!(robot.control(texts.needs_restart).is_some());
    // The program was restarted and is there now.
    robot.app.ai.activity.hello("gemini-cli-mcp-client");
    assert!(robot.control(texts.running).is_some());
    assert!(robot.control("Gemini CLI is connected").is_some());
    let button = robot.control("Gemini CLI: Disconnect").unwrap();
    robot.click(button);

    let live = robot.app.strings().ai().live;
    let switch = robot.control(live).unwrap();
    robot.click(switch);
    assert!(!robot.app.settings.live);
    robot.press(Modifiers::NONE, Key::Escape);
    assert!(robot.app.ai_dialog.is_none());
}

#[test]
fn quick_buttons_follow_the_selection() {
    let mut robot = with_rectangle();
    let from_top_bar = |at: eframe::egui::Pos2| at.y < 100.0;
    let at = robot.control("Duplicate").expect("the bar is shown");
    assert!(!from_top_bar(at) && at.y > robot.screen([50.0, 80.0]).y);
    robot.click(at);
    assert_eq!(robot.nodes(), 2);
    let at = robot.control("Delete").unwrap();
    robot.click(at);
    assert_eq!(robot.nodes(), 1);
    robot.app.editor.deselect();
    assert!(robot.control("Duplicate").is_none());
}

#[test]
fn sections_and_the_panel_stay_as_they_were_left() {
    let mut robot = with_rectangle();
    let fill = robot.control("Fill").unwrap();
    robot.click(fill);
    assert!(robot.app.settings.folded.contains("fill"));
    robot.app.settings.language = Language::Tr;
    robot.frame(vec![]);
    let strings = robot.app.strings();
    assert!(robot.control(strings.add_fill).is_none(), "still folded");
    let fill = robot.control(strings.fill).unwrap();
    robot.click(fill);
    assert!(robot.app.settings.folded.is_empty());

    let edge = pos2(SIZE.x - 20.0, 400.0);
    assert!(robot.app.canvas.point_at(edge).is_none());
    robot
        .app
        .run_command(&robot.ctx.clone(), Command::ToggleInspector);
    robot.frame(vec![]);
    assert!(robot.app.canvas.point_at(edge).is_some());
}

#[test]
fn an_answer_is_undone_as_a_whole() {
    let mut robot = with_rectangle();
    robot.app.left_tab = LeftTab::Assistant;
    let before = Arc::clone(robot.app.editor.document());
    for name in ["One", "Two"] {
        robot.app.editor.add_board(name, [100.0, 100.0]);
    }
    let after = Arc::clone(robot.app.editor.document());
    let tools = ["add_artboards"];
    robot
        .app
        .chat
        .replay("Two boards", &tools, [&before, &after]);

    // Changes that the user makes later are not lost with it.
    let texts = robot.app.strings().ai();
    robot
        .app
        .editor
        .edit(|document| document.name = "Mine".into());
    assert!(robot.control(texts.undo_answer).is_none());
    assert!(robot.control(texts.show_changes).is_none());
    robot.press(Modifiers::COMMAND, Key::Z);

    let zoom = robot.app.canvas.view.zoom;
    let show = robot.control(texts.show_changes).unwrap();
    robot.click(show);
    robot.frame(vec![]);
    robot.frame(vec![]);
    assert!(
        robot.app.canvas.view.zoom != zoom,
        "looks at the new boards"
    );
    robot
        .app
        .run_chat_action(ChatAction::Steps(StepsAction::Undo(before)));
    assert_eq!(robot.app.editor.document().artboards.len(), 1);
    assert!(robot.control(texts.show_changes).is_none());
}

#[test]
fn the_bar_shows_connected_programs() {
    let mut robot = Robot::with_board();
    let texts = robot.app.strings().ai();
    assert!(robot.control(texts.connect_program).is_some());
    robot.app.added = vec!["Cursor"];
    assert!(robot.control("Cursor added").is_some());
    let activity = robot.app.ai.activity.clone();
    activity.step("cursor-vscode", "add_nodes", Outcome::Done);
    assert!(robot.control("Cursor is connected").is_some());
    activity.hello("zed");
    assert!(robot.control("2 AI programs connected").is_some());
    robot.app.settings.live = false;
    assert!(robot.control(texts.access_off_short).is_some());
}

#[test]
fn a_window_takes_the_programs_over() {
    let folder = TestFolder::new("take-over");
    let mut robot = Robot::with_board();
    let other = open_two_windows(&mut robot, &folder);
    robot.app.ai_dialog = Some(AiDialog::with_programs(AiTab::Programs, Vec::new()));
    robot.frame(vec![]);
    let texts = robot.app.strings().ai();
    let button = robot.control(texts.use_this_window).unwrap();
    robot.click(button);
    assert!(robot.app.ai.live.as_ref().unwrap().is_current());
    assert!(!other.is_current());
    robot.frame(vec![]);
    assert!(robot.control(texts.use_this_window).is_none());
    assert!(robot.control(texts.test).is_some());
}

#[test]
fn a_moved_oxanva_is_repaired() {
    let folder = TestFolder::new("repair");
    let file = folder.0.join(".cursor/mcp.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let old = r#"{"mcpServers":{"oxanva":{"command":"C:\\old.exe"}}}"#;
    std::fs::write(&file, old).unwrap();
    let mut robot = Robot::with_board();
    let found = programs(&folder.0, &folder.0.join("roaming"), |_| None);
    robot.app.ai_dialog = Some(AiDialog::with_programs(AiTab::Programs, found));
    robot.frame(vec![]);
    let button = robot.control("Cursor: Repair").unwrap();
    robot.click(button);
    assert!(!std::fs::read_to_string(&file).unwrap().contains("old.exe"));
    assert!(robot.control("Cursor: Disconnect").is_some());
}
