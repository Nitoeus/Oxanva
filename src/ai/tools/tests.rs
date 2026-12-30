mod anchors;

use std::sync::mpsc;
use std::thread;

use serde_json::{Value, json};

use super::*;
use crate::io::TestFolder;
use crate::model::{Id, NodeKind, Paint, State};

fn call(tools: &Toolbox, name: &str, args: Value) -> Value {
    let result = tools.call(name, args);
    let output = result.unwrap_or_else(|error| panic!("{name}: {error}"));
    serde_json::from_str(&output.text).unwrap_or(Value::String(output.text))
}

/// A toolbox with one artboard and its id.
fn with_board() -> (Toolbox, Id) {
    let tools = Toolbox::in_memory();
    let board = json!({ "name": "Home", "width": 390, "height": 844, "background": "#101014" });
    let boards = call(&tools, "add_artboards", json!({ "artboards": [board] }));
    let id = boards[0]["id"].as_u64().unwrap();
    (tools, id)
}

fn button() -> Value {
    json!({
        "type": "group", "name": "Play button", "x": 20, "y": 30,
        "children": [
            {
                "type": "rectangle", "name": "Back", "width": 200, "height": 48,
                "corner_radius": 12, "fill": "accent",
                "effects": [{ "type": "drop_shadow", "color": "#00000040", "y": 4, "size": 12 }],
            },
            {
                "type": "text", "name": "Label", "text": "Play", "width": 200, "height": 48,
                "fill": "#ffffff", "font_size": 18, "font_weight": 600,
                "align": "center", "vertical_align": "middle",
            },
        ],
    })
}

fn with_button() -> (Toolbox, Id, Value) {
    let (tools, board) = with_board();
    let colors = json!({ "colors": [{ "name": "accent", "color": "#3366ff" }] });
    call(&tools, "set_colors", colors);
    let added = call(&tools, "add_nodes", json!({ "nodes": [button()] }));
    (tools, board, added[0].clone())
}

#[test]
fn a_screen_is_built_changed_and_undone() {
    let (tools, board, button) = with_button();
    assert_eq!(
        (&button["width"], &button["height"]),
        (&json!(200.0), &json!(48.0))
    );
    let listed = call(&tools, "get_nodes", json!({ "ids": [board] }));
    let back = &listed[0]["children"][0]["children"][0];
    assert_eq!(
        (&back["fill"], &back["type"]),
        (&json!("accent"), &json!("rectangle"))
    );

    let label = button["children"][1]["id"].clone();
    let update = json!({ "id": label, "text": "Start", "fill": "accent" });
    call(&tools, "update_nodes", json!({ "updates": [update] }));
    let text = |tools: &Toolbox| {
        let document = tools.document();
        let node = document.node(label.as_u64().unwrap()).unwrap();
        let NodeKind::Text(content) = &node.kind else {
            panic!("not a text")
        };
        content.text.clone()
    };
    assert_eq!(text(&tools), "Start");
    call(&tools, "undo", Value::Null);
    assert_eq!(text(&tools), "Play");

    // Items with a palette color follow it.
    let colors = json!({ "colors": [{ "name": "Accent", "color": "#112233" }] });
    call(&tools, "set_colors", colors);
    let document = tools.document();
    assert_eq!(document.colors.len(), 1);
    let back = document
        .node(button["children"][0]["id"].as_u64().unwrap())
        .unwrap();
    assert!(matches!(back.fills[0].paint, Paint::Solid(color) if color.hex() == "#112233"));

    call(&tools, "delete_items", json!({ "ids": [button["id"]] }));
    assert!(tools.document().board(board).unwrap().nodes.is_empty());
}

#[test]
fn stacks_texts_and_drawings_get_their_size() {
    let (tools, _) = with_board();
    let long = "A longer text that needs more than a single line to fit in here";
    let icon = "<svg xmlns='http://www.w3.org/2000/svg' width='24' height='24'>\
                <circle cx='12' cy='12' r='10' fill='#ff0000'/></svg>";
    let stack = json!({
        "type": "group", "layout": { "type": "stack", "gap": 10 },
        "children": [
            { "type": "text", "text": "Title", "font_size": 24 },
            { "type": "text", "text": long, "width": 120 },
            { "type": "svg", "svg": icon, "name": "Icon", "width": 48 },
        ],
    });
    let added = call(&tools, "add_nodes", json!({ "nodes": [stack] }));
    let children = added[0]["children"].as_array().unwrap();
    let number = |index: usize, name: &str| children[index][name].as_f64().unwrap();
    assert!(number(0, "width") > 30.0);
    assert_eq!(number(1, "width"), 120.0);
    assert!(number(1, "height") > 40.0, "the text wraps");
    assert!((number(1, "y") - number(0, "height") - 10.0).abs() < 0.1);
    assert!(
        (35.0..=48.5).contains(&number(2, "width")),
        "{}",
        number(2, "width")
    );
}

#[test]
fn components_have_states_and_links() {
    let (tools, board, button) = with_button();
    let made = json!({ "ids": [button["id"]], "name": "Button" });
    let made = call(&tools, "create_component", made);
    let component = made["component"]["id"].clone();
    let state = json!({ "component": component, "state": "hover" });
    call(&tools, "add_component_state", state.clone());
    assert!(tools.call("add_component_state", state).is_err());

    let instance = json!({
        "type": "instance", "component": "Button", "state": "hover", "y": 200,
        "overrides": [{ "node": "Label", "text": "Quit" }],
    });
    let added = call(&tools, "add_nodes", json!({ "nodes": [instance] }));
    let id = added[0]["id"].as_u64().unwrap();
    let kind = tools.document().node(id).unwrap().kind.clone();
    let NodeKind::Instance {
        state, overrides, ..
    } = kind
    else {
        panic!("not an instance")
    };
    assert_eq!(
        (state, overrides[0].text.as_deref()),
        (State::Hover, Some("Quit"))
    );

    let copy = call(&tools, "duplicate", json!({ "ids": [board] }));
    let target = copy["artboards"][0]["id"].clone();
    let links = json!([
        { "source": id, "target": target, "transition": "fade" },
        { "source": id, "trigger": "hover", "action": "set_state", "state": "hover" },
        { "source": id, "trigger": "key", "key": "Escape", "action": "back" },
    ]);
    call(
        &tools,
        "add_links",
        json!({ "links": links, "start": target }),
    );
    let document = tools.document();
    assert_eq!((document.links.len(), document.start), (3, target.as_u64()));
    assert_eq!(document.artboards.len(), 2);
}

#[test]
fn items_are_grouped_and_moved() {
    let (tools, board) = with_board();
    let shapes = json!([
        { "type": "rectangle", "name": "a" },
        { "type": "ellipse", "name": "b", "x": 150 },
        { "type": "star", "name": "c", "y": 300 },
    ]);
    let added = call(&tools, "add_nodes", json!({ "nodes": shapes }));
    let id = |index: usize| added[index]["id"].clone();
    let group = json!({ "ids": [id(0), id(1)], "kind": "stack", "name": "Row" });
    let group = call(&tools, "group_nodes", group);
    assert_eq!(
        (&group["name"], &group["children"][1]["name"]),
        (&json!("Row"), &json!("b"))
    );
    let into = json!({ "updates": [{ "id": id(2), "parent": group["id"], "index": 0 }] });
    call(&tools, "update_nodes", into);
    let document = tools.document();
    assert_eq!(document.board(board).unwrap().nodes.len(), 1);
    call(&tools, "ungroup", json!({ "ids": [group["id"]] }));
    assert_eq!(tools.document().board(board).unwrap().nodes.len(), 3);
}

#[test]
fn mistakes_are_explained_and_change_nothing() {
    let (tools, _) = with_board();
    let before = tools.document();
    let one = |node: Value| json!({ "nodes": [{ "type": "rectangle" }, node] });
    for (name, args) in [
        ("fly", json!({})),
        ("add_nodes", one(json!({ "type": "dragon" }))),
        (
            "add_nodes",
            one(json!({ "type": "rectangle", "fill": "no such color" })),
        ),
        (
            "add_nodes",
            one(json!({ "type": "rectangle", "colour": "#ffffff" })),
        ),
        (
            "add_nodes",
            one(json!({ "type": "rectangle", "font_size": 3 })),
        ),
        (
            "add_nodes",
            one(json!({ "type": "rectangle", "width": -5 })),
        ),
        (
            "add_nodes",
            one(json!({ "type": "ellipse", "corner_radius": 3 })),
        ),
        ("add_nodes", one(json!({ "type": "group" }))),
        ("add_nodes", one(json!({ "type": "text" }))),
        ("add_nodes", one(json!({ "type": "svg", "svg": "<svg" }))),
        (
            "add_nodes",
            one(json!({ "type": "instance", "component": "x" })),
        ),
        ("add_artboards", json!({ "artboards": [{ "name": "x" }] })),
        (
            "update_nodes",
            json!({ "updates": [{ "id": 999, "x": 1 }] }),
        ),
        ("delete_items", json!({ "ids": [999] })),
        ("get_nodes", json!({ "ids": [999] })),
        ("render_preview", json!({ "id": 999 })),
        ("save_project", json!({ "path": "relative.rxd" })),
    ] {
        let error = tools
            .call(name, args.clone())
            .expect_err(&format!("{name} {args}"));
        assert!(error.len() > 8, "{name}: {error}");
    }
    assert_eq!(tools.document(), before);
}

#[test]
fn pictures_and_files_are_written() {
    let (tools, board, button) = with_button();
    for id in [json!(board), button["id"].clone()] {
        let output = tools.call("render_preview", json!({ "id": id })).unwrap();
        let picture = image::load_from_memory(&output.png.unwrap()).unwrap();
        assert!(picture.width() <= 1400 && picture.height() <= 1400);
        assert!(picture.width() > 100);
    }
    let folder = TestFolder::new("ai-files");
    let path = folder.0.join("game.rxd");
    call(&tools, "save_project", json!({ "path": path }));
    let other = Toolbox::in_memory();
    let saving = json!({ "path": path });
    assert!(
        other.call("save_project", saving.clone()).is_err(),
        "asks first"
    );
    call(&other, "open_project", saving.clone());
    assert_eq!(other.document().artboards.len(), 1);
    call(&other, "delete_items", json!({ "ids": [board] }));
    assert!(other.call("open_project", saving).is_err(), "keeps changes");
    call(&other, "new_project", json!({ "discard_changes": true }));
}

#[test]
fn every_tool_is_described_and_exists() {
    let tools = Toolbox::in_memory();
    for def in definitions() {
        assert_eq!(def.input["type"], "object", "{}", def.name);
        assert!(def.description.len() > 15, "{}", def.name);
        // Most of them complain about the missing arguments.
        if let Err(error) = tools.call(def.name, json!({})) {
            assert!(!error.contains("unknown tool"), "{error}");
        }
        assert_eq!(is_offered(def.name), !def.uses_files);
    }
}

#[test]
fn the_window_answers_from_its_own_thread() {
    let (wake, woken) = mpsc::channel();
    let (tools, requests) = Toolbox::for_window(move || wake.send(()).unwrap());
    let caller = thread::spawn(move || {
        let refused = tools.call_offered("new_project", json!({}));
        let board = json!({ "artboards": [{ "width": 10, "height": 10 }] });
        (refused, tools.call_offered("add_artboards", board))
    });
    let mut editor = Editor::new(Document::new("x"), None);
    woken.recv().unwrap();
    requests.recv().unwrap().answer(&mut editor);
    let (refused, added) = caller.join().unwrap();
    assert!(refused.unwrap_err().contains("only the user"));
    assert!(added.is_ok());
    assert_eq!(editor.document().artboards.len(), 1);
}
