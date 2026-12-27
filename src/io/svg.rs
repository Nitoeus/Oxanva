//! SVG import. Shapes, groups, text and paints become items that can be
//! edited like any other.

mod color_names;
mod css;
mod holes;
mod look;
mod paint;
mod path;
mod picture;
mod reader;
mod shapes;
mod style;
#[cfg(test)]
mod tests;
mod text;
mod values;
mod xml;

use crate::model::{ImageAsset, Node};
use reader::{Context, Reader, view, view_box};
use values::length;
use xml::Element;

pub const EXTENSION: &str = "svg";

/// The size that browsers give to drawings without one.
const DEFAULT_SIZE: [f32; 2] = [300.0, 150.0];

/// A file that has been read but not yet turned into items.
pub struct Source {
    root: Element,
    css: String,
    size: [f32; 2],
}

/// Items that wait for ids and a place in the project.
pub struct Drawing {
    /// The coordinates start at the drawing's top left corner.
    pub node: Node,
    /// The pictures in `node` point to these by id.
    pub pictures: Vec<ImageAsset>,
    /// Something is missing or looks different.
    pub simplified: bool,
}

/// Whether text from the clipboard looks like an SVG file.
pub fn is_svg(text: &str) -> bool {
    let text = text.trim_start();
    text.starts_with("<svg")
        || ["<?xml", "<!--", "<!DOCTYPE svg"]
            .iter()
            .any(|start| text.starts_with(start))
            && text.contains("<svg")
}

impl Source {
    pub fn parse(text: &str) -> Result<Self, String> {
        let root = xml::parse(text)?;
        if root.name != "svg" {
            return Err(format!(
                "the file contains <{}> instead of <svg>",
                root.name
            ));
        }
        let mut css = String::new();
        let mut open = vec![&root];
        while let Some(element) = open.pop() {
            if element.name == "style" {
                css += &element.text();
            }
            open.extend(element.elements());
        }
        let side = |name| {
            let text = root.attribute(name).filter(|text| !text.contains('%'))?;
            length(text, 0.0, 16.0).filter(|side| *side > 0.0)
        };
        let area = view_box(&root).map(|area| [area.width, area.height]);
        let size = match (side("width"), side("height"), area) {
            (Some(width), Some(height), _) => [width, height],
            (Some(width), None, Some(area)) => [width, width * area[1] / area[0]],
            (None, Some(height), Some(area)) => [height * area[0] / area[1], height],
            (None, None, Some(area)) => area,
            (width, height, None) => [
                width.unwrap_or(DEFAULT_SIZE[0]),
                height.unwrap_or(DEFAULT_SIZE[1]),
            ],
        };
        Ok(Self {
            css: css::without_comments(&css),
            root,
            size,
        })
    }

    pub fn size(&self) -> [f32; 2] {
        self.size
    }

    /// Turns the file into items, `scale` times as large as it says.
    pub fn draw(&self, name: &str, scale: f32) -> Result<Drawing, String> {
        let mut reader = Reader::new(&self.root, &self.css);
        let size = self.size.map(|side| side * scale);
        let (transform, viewport) = view(&self.root, size, scale);
        let node = reader.element(&self.root, &Context::new(transform, viewport))?;
        let mut node = node.ok_or("the file has nothing that can be drawn")?;
        node.name = name.to_owned();
        Ok(Drawing {
            node,
            pictures: reader.pictures,
            simplified: reader.simplified,
        })
    }
}
