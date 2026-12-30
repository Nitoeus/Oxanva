//! SVG export. Text becomes outlines, so it looks the same without the font.

mod filter;
mod paint;
mod parts;

use std::collections::HashMap;
use std::sync::Arc;

use tiny_skia::Transform;

use crate::model::{
    BlendMode, Bounds, Color, Gradient, GroupLayout, Id, ImageContent, Node, NodeKind, Paint,
    Stroke, StrokeAlign, StrokeCap, StrokeJoin, encode_base64,
};
use crate::ops::components;
use crate::render::{Scene, mixes_inside, nine_slice_spans, path_box, shapes, source_rect};

use super::format::{escape_xml, matrix, number, path_data};
use super::{Content, Sheet};

pub use parts::image_parts;
use parts::{rect_attributes, solid, stops};

pub struct Svg {
    pub text: String,
    /// Something looks different, because SVG has no exact counterpart.
    pub simplified: bool,
}

pub fn export(scene: Scene<'_>, content: &Content) -> Option<Svg> {
    let sheet = Sheet::new(scene, content)?;
    let mut writer = Writer::new(scene, "");
    let [width, height] = sheet.size.map(number);
    if let Some(color) = sheet.background {
        let fill = solid("fill", color);
        writer.body += &format!("<rect width=\"{width}\" height=\"{height}\"{fill}/>\n");
    }
    for (transform, node) in &sheet.items {
        writer.node(*transform, node);
    }
    let defs = writer.defs_element();
    let text = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" \
         viewBox=\"0 0 {width} {height}\">\n{defs}{}</svg>\n",
        writer.body
    );
    Some(Svg {
        text,
        simplified: writer.simplified,
    })
}

/// The shape of one node with its effects, for a page that takes care of the
/// place, rotation, opacity and blend mode. Ids start with `prefix`.
pub fn inline(scene: Scene<'_>, node: &Node, prefix: &str) -> Svg {
    let mut writer = Writer::new(scene, prefix);
    let mut attributes = String::new();
    if let Some(id) = writer.filter(node) {
        attributes += &format!(" filter=\"url(#{id})\"");
    }
    if mixes_inside(node) {
        attributes += " style=\"isolation:isolate\"";
    }
    writer.shape(node);
    // Nothing is shown without a width or height, as straight lines have it.
    let [width, height] = node.size().map(|side| number(side.max(1.0)));
    let text = format!(
        "<svg width=\"{width}\" height=\"{height}\" aria-hidden=\"true\">{}<g{attributes}>{}</g></svg>",
        writer.defs_element(),
        writer.body
    );
    Svg {
        text: text.replace('\n', ""),
        simplified: writer.simplified,
    }
}

struct Writer<'a> {
    scene: Scene<'a>,
    id_prefix: String,
    defs: String,
    body: String,
    next_id: u32,
    /// Element ids of the pictures already in `defs`.
    images: HashMap<Id, String>,
    simplified: bool,
}

impl<'a> Writer<'a> {
    fn new(scene: Scene<'a>, id_prefix: &str) -> Self {
        Self {
            scene,
            id_prefix: id_prefix.to_owned(),
            defs: String::new(),
            body: String::new(),
            next_id: 1,
            images: HashMap::new(),
            simplified: false,
        }
    }
}

impl Writer<'_> {
    fn defs_element(&self) -> String {
        if self.defs.is_empty() {
            String::new()
        } else {
            format!("<defs>\n{}</defs>\n", self.defs)
        }
    }

    fn new_id(&mut self, prefix: &str) -> String {
        let id = format!("{}{prefix}{}", self.id_prefix, self.next_id);
        self.next_id += 1;
        id
    }

    /// Runs `write` and returns what it added instead of keeping it.
    fn capture(&mut self, write: impl FnOnce(&mut Self)) -> String {
        let outer = std::mem::take(&mut self.body);
        write(self);
        std::mem::replace(&mut self.body, outer)
    }

    fn node(&mut self, parent: Transform, node: &Node) {
        if !node.visible || node.opacity <= 0.0 {
            return;
        }
        self.simplified |= node.background_blur() > 0.0;
        let transform = parent.pre_concat(node.transform());
        let mut attributes = format!(" data-name=\"{}\"", escape_xml(&node.name));
        if transform != Transform::identity() {
            attributes += &format!(" transform=\"matrix({})\"", matrix(transform).join(" "));
        }
        if node.opacity < 1.0 {
            attributes += &format!(" opacity=\"{}\"", number(node.opacity));
        }
        if node.blend != BlendMode::Normal {
            attributes += &format!(" style=\"mix-blend-mode:{}\"", node.blend.css());
        } else if mixes_inside(node) {
            attributes += " style=\"isolation:isolate\"";
        }
        if let Some(id) = self.filter(node) {
            attributes += &format!(" filter=\"url(#{id})\"");
        }
        self.body += &format!("<g{attributes}>\n");
        self.content(node);
        self.body += "</g>\n";
    }

    fn content(&mut self, node: &Node) {
        match &node.kind {
            NodeKind::Group {
                children,
                layout: GroupLayout::Free,
                mask: true,
            } => {
                let Some((shape, content)) = children.split_first() else {
                    return;
                };
                let cutout = self.capture(|w| w.node(Transform::identity(), shape));
                let id = self.new_id("mask");
                self.defs +=
                    &format!("<mask id=\"{id}\" style=\"mask-type:alpha\">\n{cutout}</mask>\n");
                self.body += &format!("<g mask=\"url(#{id})\">\n");
                for child in content {
                    self.node(Transform::identity(), child);
                }
                self.body += "</g>\n";
            }
            NodeKind::Group {
                children, layout, ..
            } => {
                let offsets = layout.offsets();
                let cell = self.capture(|w| {
                    for child in children {
                        w.node(Transform::identity(), child);
                    }
                });
                if offsets.len() == 1 {
                    self.body += &cell;
                    return;
                }
                let id = self.new_id("cell");
                self.body += &format!("<g id=\"{id}\">\n{cell}</g>\n");
                for [x, y] in offsets.into_iter().skip(1).map(|o| o.map(number)) {
                    self.body += &format!("<use href=\"#{id}\" x=\"{x}\" y=\"{y}\"/>\n");
                }
            }
            NodeKind::Instance { .. } => {
                for child in components::expand(self.scene.document, node) {
                    self.node(Transform::identity(), &child);
                }
            }
            NodeKind::Image(content) => {
                self.image(content, node.size());
                self.shape(node);
            }
            _ => self.shape(node),
        }
    }

    fn shape(&mut self, node: &Node) {
        let Some(path) = shapes::outline(node) else {
            return;
        };
        let data = path_data(&path);
        let area = path_box(&path).expanded(1.0);
        for part in shapes::filled(node) {
            let data = path_data(&part.path);
            for fill in part.shown_fills() {
                let fill = self.paint("fill", fill, node.size(), area);
                self.body += &format!("<path d=\"{data}\"{fill}/>\n");
            }
        }
        let is_closed = shapes::is_closed(node);
        for stroke in node.shown_strokes() {
            let area = area.expanded(stroke.width * 4.0);
            let line = (!is_closed).then(|| shapes::with_ends(&path, stroke));
            if let Some(line) = line.flatten() {
                let data = path_data(&line);
                let fill = self.paint("fill", &stroke.fill, node.size(), area);
                self.body += &format!("<path d=\"{data}\"{fill}/>\n");
                continue;
            }
            self.stroke(stroke, &data, node.size(), area, is_closed);
        }
    }

    fn stroke(&mut self, stroke: &Stroke, data: &str, size: [f32; 2], area: Bounds, closed: bool) {
        let mut width = stroke.width;
        let mut attributes = self.paint("stroke", &stroke.fill, size, area);
        if closed && stroke.align != StrokeAlign::Center {
            // Twice the width, with the unwanted side cut away.
            width *= 2.0;
            if stroke.align == StrokeAlign::Inside {
                let id = self.new_id("clip");
                self.defs += &format!("<clipPath id=\"{id}\"><path d=\"{data}\"/></clipPath>\n");
                attributes += &format!(" clip-path=\"url(#{id})\"");
            } else {
                let id = self.new_id("mask");
                let place = rect_attributes(area);
                self.defs += &format!(
                    "<mask id=\"{id}\" maskUnits=\"userSpaceOnUse\"{place}>\
                     <rect{place} fill=\"#fff\"/><path d=\"{data}\"/></mask>\n"
                );
                attributes += &format!(" mask=\"url(#{id})\"");
            }
        }
        if let Some(dash) = stroke.dash {
            attributes += &format!(" stroke-dasharray=\"{}\"", dash.map(number).join(" "));
        }
        attributes += match stroke.cap {
            StrokeCap::Flat => "",
            StrokeCap::Round => " stroke-linecap=\"round\"",
            StrokeCap::Square => " stroke-linecap=\"square\"",
        };
        attributes += match stroke.join {
            StrokeJoin::Miter => "",
            StrokeJoin::Round => " stroke-linejoin=\"round\"",
            StrokeJoin::Bevel => " stroke-linejoin=\"bevel\"",
        };
        self.body += &format!(
            "<path d=\"{data}\" fill=\"none\" stroke-width=\"{}\"{attributes}/>\n",
            number(width)
        );
    }
}
