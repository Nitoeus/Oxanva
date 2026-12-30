//! CSS rules for the parts of a node.

use super::*;

pub(super) fn place(node: &Node, parent: [f32; 2], stacked: bool) -> Vec<String> {
    let bounds = node.bounds;
    if stacked {
        return vec![
            "position: relative".to_owned(),
            "flex: none".to_owned(),
            format!("width: {}", px(bounds.width)),
            format!("height: {}", px(bounds.height)),
        ];
    }
    let mut rules = vec!["position: absolute".to_owned()];
    let axes = [
        (
            node.constraints.horizontal,
            [bounds.x, bounds.width, parent[0]],
            ["left", "right", "width"],
        ),
        (
            node.constraints.vertical,
            [bounds.y, bounds.height, parent[1]],
            ["top", "bottom", "height"],
        ),
    ];
    for (anchor, [start, size, parent], [near, far, extent]) in axes {
        let end = parent - start - size;
        let percent = |value: f32| format!("{}%", number(value / parent.max(0.001) * 100.0));
        match anchor {
            Anchor::Start => rules.push(format!("{near}: {}", px(start))),
            Anchor::End => rules.push(format!("{far}: {}", px(end))),
            Anchor::Center => {
                let offset = start - parent / 2.0;
                let sign = if offset < 0.0 { '-' } else { '+' };
                rules.push(format!(
                    "{near}: calc(50% {sign} {}px)",
                    number(offset.abs())
                ));
            }
            Anchor::Stretch => {
                rules.push(format!("{near}: {}", px(start)));
                rules.push(format!("{far}: {}", px(end)));
                continue;
            }
            Anchor::Scale => {
                rules.push(format!("{near}: {}", percent(start)));
                rules.push(format!("{extent}: {}", percent(size)));
                continue;
            }
        }
        rules.push(format!("{extent}: {}", px(size)));
    }
    rules
}

pub(super) fn radius(radii: [f32; 4]) -> Option<String> {
    if radii == [0.0; 4] {
        None
    } else if radii.iter().all(|r| *r == radii[0]) {
        Some(format!("border-radius: {}", px(radii[0])))
    } else {
        Some(format!("border-radius: {}", radii.map(px).join(" ")))
    }
}

pub(super) fn font_family(family: &str) -> String {
    let family = family.replace(['"', '\\', '\n'], "");
    format!("font-family: \"{family}\", sans-serif")
}

/// Everything about a text but its color.
pub(super) fn text(content: &TextContent, rules: &mut Vec<String>) {
    rules.push(font_family(&content.font_family));
    rules.push(format!("font-size: {}", px(content.font_size)));
    rules.push(format!("font-weight: {}", content.font_weight));
    rules.push(format!("line-height: {}", number(content.line_height)));
    if content.letter_spacing != 0.0 {
        rules.push(format!("letter-spacing: {}", px(content.letter_spacing)));
    }
    if content.italic {
        rules.push("font-style: italic".to_owned());
    }
    let lines = match (content.underline, content.strikethrough) {
        (true, true) => Some("underline line-through"),
        (true, false) => Some("underline"),
        (false, true) => Some("line-through"),
        (false, false) => None,
    };
    rules.extend(lines.map(|lines| format!("text-decoration: {lines}")));
    let case = match content.case {
        TextCase::AsTyped => None,
        TextCase::Upper => Some("uppercase"),
        TextCase::Lower => Some("lowercase"),
    };
    rules.extend(case.map(|case| format!("text-transform: {case}")));
    let align = match content.align {
        TextAlign::Left => "left",
        TextAlign::Center => "center",
        TextAlign::Right => "right",
        TextAlign::Justify => "justify",
    };
    rules.push(format!("text-align: {align}"));
    let vertical = match content.vertical {
        VerticalAlign::Top => None,
        VerticalAlign::Middle => Some("center"),
        VerticalAlign::Bottom => Some("end"),
    };
    rules.extend(vertical.map(|place| format!("align-content: {place}")));
    let space = if content.auto_size { "pre" } else { "pre-wrap" };
    rules.push(format!("white-space: {space}"));
}

pub(super) fn image(content: &crate::model::ImageContent, url: &str, rules: &mut Vec<String>) {
    if let Some([left, top, right, bottom]) = content.nine_slice {
        let slice = [top, right, bottom, left];
        rules.push("box-sizing: border-box".to_owned());
        rules.push("border-style: solid".to_owned());
        rules.push(format!("border-width: {}", slice.map(px).join(" ")));
        rules.push(format!("border-image-source: {url}"));
        rules.push(format!(
            "border-image-slice: {} fill",
            slice.map(number).join(" ")
        ));
        return;
    }
    let [left, top, right, bottom] = content.crop;
    let percent = |value: f32| format!("{}%", number(value * 100.0));
    let size = |cut: f32| percent(1.0 / (1.0 - cut).max(0.001));
    let position = |start: f32, end: f32| {
        let cut = start + end;
        percent(if cut > 0.0 { start / cut } else { 0.0 })
    };
    rules.push(format!("background-image: {url}"));
    rules.push(format!(
        "background-size: {} {}",
        size(left + right),
        size(top + bottom)
    ));
    rules.push(format!(
        "background-position: {} {}",
        position(left, right),
        position(top, bottom)
    ));
}

pub(super) fn group(node: &Node, layout: GroupLayout, mask: bool, rules: &mut Vec<String>) {
    match layout {
        GroupLayout::Free => {}
        GroupLayout::Stack {
            direction,
            gap,
            padding,
            align,
        } => {
            let direction = match direction {
                Direction::Horizontal => "row",
                Direction::Vertical => "column",
            };
            let align = match align {
                TextAlign::Left | TextAlign::Justify => "flex-start",
                TextAlign::Center => "center",
                TextAlign::Right => "flex-end",
            };
            rules.push("display: flex".to_owned());
            rules.push("box-sizing: border-box".to_owned());
            rules.push(format!("flex-direction: {direction}"));
            rules.push(format!("align-items: {align}"));
            rules.push(format!("gap: {}", px(gap)));
            rules.push(format!("padding: {}", px(padding)));
        }
        GroupLayout::Repeat {
            columns, cell, gap, ..
        } => {
            rules.push("display: grid".to_owned());
            rules.push(format!(
                "grid-template-columns: repeat({columns}, {})",
                px(cell[0])
            ));
            rules.push(format!("grid-auto-rows: {}", px(cell[1])));
            rules.push(format!("gap: {} {}", px(gap[1]), px(gap[0])));
        }
    }
    if mask && let Some(shape) = node.children().first() {
        if node.scroll.is_on() {
            let axis = |is_on: bool| if is_on { "auto" } else { "hidden" };
            let (x, y) = (axis(node.scroll.horizontal), axis(node.scroll.vertical));
            rules.push(format!("overflow: {x} {y}"));
        } else {
            rules.push("overflow: hidden".to_owned());
        }
        match &shape.kind {
            NodeKind::Rectangle { corner_radii, .. } => rules.extend(radius(*corner_radii)),
            NodeKind::Ellipse { .. } => rules.push("border-radius: 50%".to_owned()),
            _ => {}
        }
    }
}
