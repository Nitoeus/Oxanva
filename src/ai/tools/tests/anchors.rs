//! Items that follow the size of their parent.

use super::*;

fn wide_button() -> Value {
    json!({
        "type": "group", "name": "Sign in", "x": 24, "y": 700, "width": 342, "height": 54,
        "anchor_x": "stretch", "anchor_y": "end",
        "children": [
            { "type": "rectangle", "width": 342, "height": 54, "anchor_x": "stretch" },
            {
                "type": "text", "text": "Sign in", "width": 342, "height": 54,
                "align": "center", "anchor_x": "stretch",
            },
        ],
    })
}

#[test]
fn anchored_items_follow_the_artboard() {
    let (tools, board) = with_board();
    let icon = "<svg xmlns='http://www.w3.org/2000/svg' width='24' height='24'>\
                <circle cx='12' cy='12' r='10' fill='#ff0000'/></svg>";
    let icon = json!({ "type": "svg", "svg": icon, "x": 342, "anchor_x": "end" });
    let added = call(
        &tools,
        "add_nodes",
        json!({ "nodes": [wide_button(), icon] }),
    );
    let sizes = |button: &Value| {
        let children = button["children"].as_array().unwrap();
        let widths = children.iter().map(|child| child["width"].clone());
        (button["width"].clone(), widths.collect::<Vec<_>>())
    };
    let wide = |width: f32| (json!(width), vec![json!(width); 2]);
    assert_eq!(
        sizes(&added[0]),
        wide(342.0),
        "nothing grows when it is new"
    );

    let read = || call(&tools, "get_nodes", json!({ "ids": [board] }))[0]["children"].clone();
    let old = read();
    assert_eq!(
        (&old[0]["anchor_x"], &old[0]["anchor_y"]),
        (&json!("stretch"), &json!("end"))
    );
    assert_eq!(old[1]["anchor_x"], json!("end"));
    assert!(old[1].get("anchor_y").is_none(), "the usual is not listed");

    let larger = json!({ "updates": [{ "id": board, "width": 430, "height": 932 }] });
    call(&tools, "update_artboards", larger);
    let new = read();
    assert_eq!(sizes(&new[0]), wide(382.0));
    assert_eq!(new[0]["y"], json!(788.0));
    let moved = new[1]["x"].as_f64().unwrap() - old[1]["x"].as_f64().unwrap();
    assert_eq!(moved, 40.0);

    let id = &new[0]["id"];
    let back = json!({ "updates": [{ "id": id, "anchor_x": "start" }] });
    call(&tools, "update_nodes", back);
    assert!(read()[0].get("anchor_x").is_none());
    assert_eq!(read()[0]["anchor_y"], json!("end"), "the other one stays");
    let wrong = json!({ "updates": [{ "id": id, "anchor_x": "left" }] });
    assert!(tools.call("update_nodes", wrong).is_err());
}
