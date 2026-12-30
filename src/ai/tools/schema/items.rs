//! Schemas of artboards and items.

use serde_json::{Value, json};

use super::{choice, object};

const COLOR: &str = "#rrggbb, #rrggbbaa or the name of a palette color.";

pub fn board(required: &[&str]) -> Value {
    let mut properties = json!({
        "name": { "type": "string" },
        "x": { "type": "number" },
        "y": { "type": "number" },
        "width": { "type": "number" },
        "height": { "type": "number" },
        "background": { "type": "string", "description": format!("{COLOR} none is transparent.") },
        "visible_height": { "type": "number", "description": "Height the prototype shows at once; the rest scrolls." },
    });
    if required.contains(&"id") {
        properties["id"] = json!({ "type": "integer" });
    }
    object(properties, required)
}

fn fields() -> Value {
    let number = json!({ "type": "number" });
    let switch = json!({ "type": "boolean" });
    let mut fields = json!({
        "name": { "type": "string", "description": "Short and clear, such as Title or Play button." },
        "x": number, "y": number, "width": number, "height": number,
        "rotation": { "type": "number", "description": "Degrees clockwise around the center." },
        "opacity": { "type": "number", "description": "0 to 1" },
        "blend": { "type": "string", "description": "normal, multiply, screen, overlay, soft_light, darken, lighten, color_dodge and others." },
        "visible": switch, "locked": switch,
        "fixed": { "type": "boolean", "description": "Stays in place while the prototype scrolls." },
        "fill": { "description": format!("{COLOR} none removes it. Or a gradient: {{\"type\":\"linear\",\"angle\":180,\"stops\":[{{\"position\":0,\"color\":\"#ffffff\"}},{{\"position\":1,\"color\":\"#000000\"}}]}}; types linear, radial, angular, diamond; the angle is the one of CSS. Also the color of texts.") },
        "stroke": { "description": "none, or {\"color\":\"#000000\",\"width\":1,\"align\":\"inside|center|outside\",\"dash\":[4,4],\"cap\":\"flat|round|square\",\"start\":\"none|arrow|triangle|circle|bar\",\"end\":\"arrow\"}; everything but color is optional." },
        "effects": {
            "type": "array",
            "items": { "type": "object" },
            "description": "Replaces all effects. Example: [{\"type\":\"drop_shadow\",\"color\":\"#00000040\",\"x\":0,\"y\":4,\"size\":12,\"spread\":0}]. Types: drop_shadow, inner_shadow, outer_glow, inner_glow, layer_blur, background_blur, grain.",
        },
        "corner_radius": { "description": "Rectangles: one number or [top left, top right, bottom right, bottom left]." },
        "smoothing": { "type": "number", "description": "Rectangles: 0 to 1 for smoother corners." },
        "sides": { "type": "integer", "description": "Polygons." },
        "points": { "type": "integer", "description": "Stars." },
        "inner": { "type": "number", "description": "Stars: inner size, 0 to 1." },
        "text": { "type": "string" },
        "text_style": { "type": "string", "description": "Name of a text style of the project." },
        "font_family": { "type": "string", "description": "An installed font; Segoe UI if missing." },
        "font_size": { "type": "number", "description": "16 if missing." },
        "font_weight": { "type": "integer", "description": "100 to 900; 400 if missing." },
        "line_height": { "type": "number", "description": "Multiple of the font size; 1.3 if missing." },
        "letter_spacing": number,
        "italic": switch, "underline": switch, "strikethrough": switch,
        "component": { "description": "Instances: id or name of the component." },
        "state": { "type": "string", "description": "Instances: default, hover, pressed, disabled or the name of a variant." },
        "overrides": {
            "type": "array",
            "items": object(
                json!({ "node": { "type": "string" }, "text": { "type": "string" }, "fill": {} }),
                &["node"],
            ),
            "description": "Instances: other text or fill for the item of the component with this name.",
        },
    });
    for (name, sides) in [
        ("anchor_x", "left and right"),
        ("anchor_y", "top and bottom"),
    ] {
        fields[name] = json!({
            "type": "string",
            "enum": ["start", "center", "end", "stretch", "scale"],
            "description": format!("What the item keeps when its parent changes its size, as HTML pages do with the window. Sides: {sides}. start and end keep the distance to that side, stretch to both, center to the middle; scale keeps the share. start if missing. Ignored for the children of stacks and grids."),
        });
    }
    fields["align"] = choice(&["left", "center", "right", "justify"]);
    fields["vertical_align"] = choice(&["top", "middle", "bottom"]);
    fields["case"] = choice(&["as_typed", "upper", "lower"]);
    fields["layout"] = json!({
        "type": "object",
        "description": "Groups. stack places the children one after another and ignores their position; grid repeats all children per cell.",
        "properties": {
            "type": choice(&["free", "stack", "grid"]),
            "direction": choice(&["horizontal", "vertical"]),
            "gap": number, "padding": number,
            "align": choice(&["left", "center", "right"]),
            "columns": { "type": "integer" }, "rows": { "type": "integer" },
        },
        "required": ["type"],
    });
    fields
}

pub fn node() -> Value {
    let mut fields = fields();
    fields["type"] = json!({
        "type": "string",
        "enum": ["rectangle", "ellipse", "polygon", "star", "line", "text", "svg", "group", "instance"],
        "description": "A text without width grows with its content; with a width it wraps. Groups are as large as their children.",
    });
    fields["svg"] = json!({
        "type": "string",
        "description": "For the type svg: complete code of a drawing or icon. It becomes editable items.",
    });
    fields["children"] = json!({
        "type": "array", "items": { "type": "object" },
        "description": "For groups: items with these same fields, from the bottom to the top.",
    });
    json!({ "type": "object", "properties": fields, "required": ["type"] })
}

pub fn update() -> Value {
    let mut fields = fields();
    fields["id"] = json!({ "type": "integer" });
    fields["parent"] = json!({ "type": "integer", "description": "New artboard or group. The item keeps its place on the canvas." });
    fields["index"] =
        json!({ "type": "integer", "description": "Place among the siblings; 0 is the bottom." });
    json!({ "type": "object", "properties": fields, "required": ["id"] })
}
