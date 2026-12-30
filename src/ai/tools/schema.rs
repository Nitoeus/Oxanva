//! What the tools are called and which arguments they take.

mod items;

use serde_json::{Value, json};

use items::{board, node, update};

pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    /// JSON schema of the arguments.
    pub input: Value,
    pub read_only: bool,
    /// Reads or writes files. Not offered while the window is open.
    pub uses_files: bool,
}

/// Whether the chat inside the app may use a tool.
pub fn is_offered(name: &str) -> bool {
    definitions()
        .iter()
        .any(|def| def.name == name && !def.uses_files)
}

fn ids(description: &str) -> Value {
    json!({
        "type": "array", "items": { "type": "integer" }, "minItems": 1,
        "description": description,
    })
}

fn list(item: Value) -> Value {
    json!({ "type": "array", "items": item, "minItems": 1 })
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object", "properties": properties, "required": required,
        "additionalProperties": false,
    })
}

fn choice(options: &[&str]) -> Value {
    json!({ "type": "string", "enum": options })
}

pub fn definitions() -> Vec<ToolDef> {
    let mut all = reading();
    all.extend(editing());
    all.extend(files());
    all
}

fn tool(name: &'static str, description: &'static str, input: Value) -> ToolDef {
    ToolDef {
        name,
        description,
        input,
        read_only: false,
        uses_files: false,
    }
}

fn reading() -> Vec<ToolDef> {
    let read = |name, description, input| ToolDef {
        read_only: true,
        ..tool(name, description, input)
    };
    vec![
        read(
            "get_document",
            "Lists artboards, components with their states, palette colors, text styles, links and what the user has selected. Call this first.",
            object(json!({}), &[]),
        ),
        read(
            "get_nodes",
            "Full details of artboards, component states or items with everything inside them.",
            object(
                json!({
                    "ids": ids("Artboards, states or items."),
                    "depth": { "type": "integer", "description": "Levels of groups to list; 8 if missing." },
                }),
                &["ids"],
            ),
        ),
        read(
            "render_preview",
            "Draws an artboard, a component or a single item as a picture. Look at it after every larger change and fix what overlaps, is cut off or hard to read.",
            object(
                json!({ "id": { "type": "integer", "description": "The current artboard if missing." } }),
                &[],
            ),
        ),
    ]
}

fn editing() -> Vec<ToolDef> {
    let mut link = json!({
        "source": { "type": "integer", "description": "The item that reacts." },
        "trigger": choice(&["click", "hover", "key", "gamepad", "after"]),
        "key": { "type": "string", "description": "For the trigger key, such as Enter, Escape or A." },
        "button": choice(&["a", "b", "x", "y", "up", "down", "left", "right", "start", "back"]),
        "delay_ms": { "type": "integer" },
        "action": choice(&["navigate", "overlay", "back", "set_state"]),
        "target": { "type": "integer", "description": "Artboard for navigate and overlay." },
        "state": { "type": "string", "description": "For set_state; the source must be an instance." },
        "duration_ms": { "type": "integer" },
    });
    link["transition"] = choice(&[
        "none",
        "fade",
        "slide_left",
        "slide_right",
        "slide_up",
        "slide_down",
        "auto_animate",
    ]);
    vec![
        tool(
            "add_artboards",
            "Adds artboards, which are the screens of a design. Without a position they go to the right of the others. Usual sizes: mobile 390 x 844, web 1440 x 900, game 1920 x 1080.",
            object(
                json!({ "artboards": list(board(&["name", "width", "height"])) }),
                &["artboards"],
            ),
        ),
        tool(
            "update_artboards",
            "Changes name, place, size, background or visible height of artboards. Only the given fields change.",
            object(json!({ "updates": list(board(&["id"])) }), &["updates"]),
        ),
        tool(
            "add_nodes",
            "Adds items to an artboard or group, from the bottom to the top. x and y are relative to the upper left corner of the parent. A button is a group of a rectangle and a text of the same size with align center and vertical_align middle. Use a group with a stack layout for rows and lists, and type svg for icons and drawings. Screens for phones and the web need anchors to fit other sizes: stretch for bars, cards, fields and wide buttons, and also for the background and the text inside such a group; end for what sits on the right or at the bottom. Returns the new ids and sizes.",
            object(
                json!({
                    "parent": { "type": "integer", "description": "Artboard, component state or group; the current artboard if missing." },
                    "nodes": list(node()),
                }),
                &["nodes"],
            ),
        ),
        tool(
            "update_nodes",
            "Changes items. Only the given fields change. parent and index move an item to another place in the order.",
            object(json!({ "updates": list(update()) }), &["updates"]),
        ),
        tool(
            "delete_items",
            "Deletes items, artboards, components, component states, links or palette colors by their ids.",
            object(json!({ "ids": ids("What to delete.") }), &["ids"]),
        ),
        tool(
            "duplicate",
            "Copies items, or whole artboards, which go to the right of the others.",
            object(
                json!({
                    "ids": ids("Items or artboards."),
                    "offset": {
                        "type": "array", "items": { "type": "number" }, "minItems": 2,
                        "maxItems": 2, "description": "Shift [x, y] of copied items.",
                    },
                }),
                &["ids"],
            ),
        ),
        tool(
            "group_nodes",
            "Puts existing items into a group without moving them. stack arranges them one after another, mask uses the lowest item to cut out the others, scroll makes the part outside of the artboard scrollable in the prototype.",
            object(
                json!({
                    "ids": ids("Items to group."),
                    "kind": choice(&["group", "stack", "mask", "scroll"]),
                    "name": { "type": "string" },
                }),
                &["ids"],
            ),
        ),
        tool(
            "ungroup",
            "Removes groups and keeps their items.",
            object(json!({ "ids": ids("Groups.") }), &["ids"]),
        ),
        tool(
            "create_component",
            "Turns items into a component and leaves an instance in their place. Add more instances with add_nodes.",
            object(
                json!({ "ids": ids("Items to use."), "name": { "type": "string" } }),
                &["ids"],
            ),
        ),
        tool(
            "add_component_state",
            "Adds a state to a component as a copy of the default one: hover, pressed, disabled or a variant with a name of its own. Change the copy with update_nodes and the returned ids.",
            object(
                json!({ "component": { "type": "integer" }, "state": { "type": "string" } }),
                &["component", "state"],
            ),
        ),
        tool(
            "set_colors",
            "Adds palette colors or changes those with the same name. Items that use a palette color by its name follow it.",
            object(
                json!({
                    "colors": list(object(
                        json!({
                            "name": { "type": "string" },
                            "color": { "type": "string", "description": "#rrggbb or #rrggbbaa" },
                        }),
                        &["name", "color"],
                    )),
                }),
                &["colors"],
            ),
        ),
        tool(
            "add_links",
            "Connects items to artboards for the prototype, and sets the artboard it starts with.",
            object(
                json!({
                    "links": { "type": "array", "items": object(link, &["source"]) },
                    "start": { "type": "integer", "description": "First artboard of the prototype." },
                }),
                &[],
            ),
        ),
        tool(
            "undo",
            "Takes back the last change.",
            object(json!({}), &[]),
        ),
    ]
}

fn files() -> Vec<ToolDef> {
    let file = |name, description, input| ToolDef {
        uses_files: true,
        ..tool(name, description, input)
    };
    let path = json!({ "type": "string", "description": "Absolute path of an .rxd file." });
    let discard = json!({ "type": "boolean", "description": "Throw away unsaved changes. Ask the user first." });
    vec![
        file(
            "new_project",
            "Starts an empty project. Only works while the window of Oxanva is closed.",
            object(json!({ "discard_changes": discard }), &[]),
        ),
        file(
            "open_project",
            "Opens a project. Only works while the window of Oxanva is closed.",
            object(
                json!({ "path": path, "discard_changes": discard }),
                &["path"],
            ),
        ),
        file(
            "save_project",
            "Saves the project; without a path to the file it came from. Only works while the window of Oxanva is closed.",
            object(
                json!({ "path": path, "overwrite": { "type": "boolean" } }),
                &[],
            ),
        ),
    ]
}
