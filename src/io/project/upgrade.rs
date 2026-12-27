//! Brings documents from older versions of the app up to date.

use serde_json::{Map, Value, json};

/// Version 1 had one fill, stroke and shadow per item, and a background blur.
pub fn from_version_1(value: &mut Value) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(from_version_1),
        Value::Object(object) => {
            if object.contains_key("kind") && object.contains_key("bounds") {
                upgrade_node(object);
            }
            object.values_mut().for_each(from_version_1);
        }
        _ => {}
    }
}

fn upgrade_node(node: &mut Map<String, Value>) {
    let mut take = |name: &str| node.remove(name).filter(|value| !value.is_null());
    let (fill, stroke) = (take("fill"), take("stroke"));
    let (blur, shadow) = (take("background_blur"), take("shadow"));

    let mut effects = Vec::new();
    if let Some(size) = blur.filter(|size| size.as_f64() != Some(0.0)) {
        effects.push(json!({ "kind": "background_blur", "size": size }));
    }
    if let Some(shadow) = shadow {
        effects.push(json!({
            "kind": "drop_shadow",
            "color": shadow["color"],
            "offset": shadow["offset"],
            "size": shadow["blur"],
        }));
    }
    let fills: Vec<Value> = fill
        .map(|paint| json!({ "paint": paint }))
        .into_iter()
        .collect();
    let strokes: Vec<Value> = stroke
        .map(|mut stroke| {
            stroke["fill"] = json!({ "paint": { "solid": stroke["color"] } });
            stroke
        })
        .into_iter()
        .collect();
    node.insert("fills".to_owned(), fills.into());
    node.insert("strokes".to_owned(), strokes.into());
    node.insert("effects".to_owned(), effects.into());
}
