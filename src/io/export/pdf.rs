//! PDF export with one page per target.
//!
//! Shapes, text outlines and pictures stay sharp vector content. Effects that
//! PDF cannot express, such as blur, are drawn as pictures.

mod content;

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;

use tiny_skia::{Path, PathSegment, Pixmap, Transform};

use crate::model::{
    BlendMode, Bounds, Fill, GroupLayout, Id, ImageAsset, ImageContent, ImageFit, Node, NodeKind,
    Paint, Stroke, StrokeAlign, StrokeCap, StrokeJoin,
};
use crate::ops::components;
use crate::render::{
    Scene, decode, fitted, has_background_blur, mixes_inside, path_box, shapes, source_rect,
};

use super::format::{matrix, number};
use super::pdf_image::{PdfImage, color_values, shading};
use super::svg::image_parts;
use super::{Content, Sheet};

/// Canvas units are 1/96 inch and PDF points 1/72 inch.
const POINTS: f32 = 0.75;
/// Pixels per canvas unit for content that becomes a picture.
const PICTURE_SCALE: f32 = 2.0;
/// Fixed object numbers; pages and resources follow.
const CATALOG: usize = 1;
const PAGES: usize = 2;
const RESOURCES: usize = 3;

pub fn export(scene: Scene<'_>, contents: &[Content]) -> Result<Vec<u8>, String> {
    let mut writer = Writer {
        scene,
        objects: vec![Vec::new(); RESOURCES],
        page: String::new(),
        pictures: Vec::new(),
        shadings: Vec::new(),
        alphas: BTreeSet::new(),
        images: HashMap::new(),
    };
    let mut pages = Vec::new();
    for content in contents {
        let sheet = Sheet::new(scene, content).ok_or("nothing to export")?;
        pages.push(writer.page(&sheet)?);
    }
    Ok(writer.finish(&pages))
}

struct Writer<'a> {
    scene: Scene<'a>,
    /// Object number 1 is at index 0.
    objects: Vec<Vec<u8>>,
    /// Drawing commands of the current page.
    page: String,
    pictures: Vec<usize>,
    shadings: Vec<usize>,
    alphas: BTreeSet<u8>,
    /// Pictures already in the file, by image id: name and size in pixels.
    images: HashMap<Id, (usize, [u32; 2])>,
}

impl Writer<'_> {
    fn add(&mut self, object: Vec<u8>) -> usize {
        self.objects.push(object);
        self.objects.len()
    }

    fn command(&mut self, text: &str) {
        self.page.push_str(text);
        self.page.push('\n');
    }

    fn page(&mut self, sheet: &Sheet) -> Result<usize, String> {
        let [width, height] = sheet.size.map(|side| side * POINTS);
        self.page.clear();
        // PDF counts upward from the bottom edge.
        let flip = Transform::from_row(POINTS, 0.0, 0.0, -POINTS, 0.0, height);
        self.command(&format!("{} cm", matrix(flip).join(" ")));
        if let Some(color) = sheet.background {
            self.alpha(color.alpha());
            let [w, h] = sheet.size.map(number);
            self.command(&format!("{} rg 0 0 {w} {h} re f", color_values(color)));
        }
        for (index, (transform, node)) in sheet.items.iter().enumerate() {
            if has_background_blur(self.scene.document, node) {
                // The blur needs everything below it.
                self.picture_of(sheet, sheet.bounds(), index + 1, true)?;
            } else {
                self.node(sheet, *transform, node)?;
            }
        }
        let content = std::mem::take(&mut self.page);
        let stream = format!(
            "<< /Length {} >>\nstream\n{content}endstream",
            content.len()
        );
        let stream = self.add(stream.into_bytes());
        let [width, height] = [width, height].map(number);
        let page = format!(
            "<< /Type /Page /Parent {PAGES} 0 R /MediaBox [0 0 {width} {height}] \
             /Resources {RESOURCES} 0 R /Contents {stream} 0 R >>"
        );
        Ok(self.add(page.into_bytes()))
    }

    fn node(&mut self, sheet: &Sheet, parent: Transform, node: &Node) -> Result<(), String> {
        if !node.visible || node.opacity <= 0.0 {
            return Ok(());
        }
        let transform = parent.pre_concat(node.transform());
        if needs_picture(node) {
            return self.picture(sheet, parent, node);
        }
        match &node.kind {
            NodeKind::Group {
                children, layout, ..
            } => {
                for [dx, dy] in layout.offsets() {
                    for child in children {
                        self.node(sheet, transform.pre_translate(dx, dy), child)?;
                    }
                }
            }
            NodeKind::Instance { .. } => {
                for child in components::expand(self.scene.document, node) {
                    self.node(sheet, transform, &child)?;
                }
            }
            _ => {
                self.command(&format!("q {} cm", matrix(transform).join(" ")));
                self.blend(node.blend);
                self.leaf(node)?;
                self.command("Q");
            }
        }
        Ok(())
    }

    /// Draws a node as a picture.
    fn picture(&mut self, sheet: &Sheet, parent: Transform, node: &Node) -> Result<(), String> {
        let transform = parent.pre_concat(node.transform());
        let area = self.scene.visual_bounds(node).transformed(transform);
        let single = Sheet {
            size: sheet.size,
            background: None,
            items: vec![(parent, std::sync::Arc::new(node.clone()))],
        };
        self.command("q");
        self.blend(node.blend);
        self.picture_of(&single, area, 1, false)?;
        self.command("Q");
        Ok(())
    }

    /// Draws the lowest `count` items of a sheet as one picture.
    fn picture_of(
        &mut self,
        sheet: &Sheet,
        area: Bounds,
        count: usize,
        background: bool,
    ) -> Result<(), String> {
        let left = area.x.floor().max(0.0);
        let top = area.y.floor().max(0.0);
        let width = area.right().ceil().min(sheet.size[0].ceil()) - left;
        let height = area.bottom().ceil().min(sheet.size[1].ceil()) - top;
        if width <= 0.0 || height <= 0.0 {
            return Ok(());
        }
        let limit = crate::render::MAX_SIDE / width.max(height);
        let scale = PICTURE_SCALE.min(limit);
        let side = |length: f32| (length * scale).ceil() as u32;
        let mut picture = Pixmap::new(side(width), side(height)).ok_or("a picture is too large")?;
        if background && let Some(color) = sheet.background {
            let [r, g, b, a] = color.0;
            picture.fill(tiny_skia::Color::from_rgba8(r, g, b, a));
        }
        let origin = Transform::from_scale(scale, scale).pre_translate(-left, -top);
        for (transform, node) in sheet.items.iter().take(count) {
            self.scene
                .draw_node(&mut picture, origin.pre_concat(*transform), node);
        }
        let id = self.embed(&picture)?;
        self.alpha(1.0);
        let area = Bounds::new(
            left,
            top,
            picture.width() as f32 / scale,
            picture.height() as f32 / scale,
        );
        self.place(id, area);
        Ok(())
    }

    fn alpha(&mut self, alpha: f32) {
        let level = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.alphas.insert(level);
        self.command(&format!("/A{level} gs"));
    }

    /// Stays until the next `Q`.
    fn blend(&mut self, mode: BlendMode) {
        if mode != BlendMode::Normal {
            self.command(&format!("/B{mode:?} gs"));
        }
    }

    fn finish(mut self, pages: &[usize]) -> Vec<u8> {
        let references = |ids: &[usize], prefix: &str| {
            ids.iter()
                .map(|id| format!("{prefix}{id} {id} 0 R "))
                .collect::<String>()
        };
        let kids: String = pages.iter().map(|id| format!("{id} 0 R ")).collect();
        let alphas: String = self
            .alphas
            .iter()
            .map(|level| {
                let value = number(f32::from(*level) / 255.0);
                format!("/A{level} << /ca {value} /CA {value} >> ")
            })
            .collect();
        // Our names of the modes are also those of PDF.
        let blends: String = BlendMode::ALL
            .iter()
            .map(|mode| format!("/B{mode:?} << /BM /{mode:?} >> "))
            .collect();
        self.objects[CATALOG - 1] = format!("<< /Type /Catalog /Pages {PAGES} 0 R >>").into_bytes();
        self.objects[PAGES - 1] =
            format!("<< /Type /Pages /Count {} /Kids [{kids}] >>", pages.len()).into_bytes();
        self.objects[RESOURCES - 1] = format!(
            "<< /ExtGState << {alphas}{blends}>> /XObject << {}>> /Shading << {}>> >>",
            references(&self.pictures, "/P"),
            references(&self.shadings, "/S")
        )
        .into_bytes();

        let mut file = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::with_capacity(self.objects.len());
        for (index, object) in self.objects.iter().enumerate() {
            offsets.push(file.len());
            file.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
            file.extend_from_slice(object);
            file.extend_from_slice(b"\nendobj\n");
        }
        let table = file.len();
        let count = offsets.len() + 1;
        let mut end = format!("xref\n0 {count}\n0000000000 65535 f \n");
        for offset in offsets {
            writeln!(end, "{offset:010} 00000 n ").expect("writing to a string cannot fail");
        }
        end += &format!(
            "trailer\n<< /Size {count} /Root {CATALOG} 0 R >>\nstartxref\n{table}\n%%EOF\n"
        );
        file.extend_from_slice(end.as_bytes());
        file
    }
}

/// Whether a node uses something that has no direct PDF counterpart.
fn needs_picture(node: &Node) -> bool {
    let is_container = matches!(
        node.kind,
        NodeKind::Group { .. } | NodeKind::Instance { .. }
    );
    let is_mask = matches!(
        node.kind,
        NodeKind::Group {
            layout: GroupLayout::Free,
            mask: true,
            ..
        }
    );
    let fills = match node.kind {
        NodeKind::Image(_) => 1,
        NodeKind::Line => 0,
        _ => node.shown_fills().count(),
    };
    // Overlapping parts must fade and mix together, not one by one.
    let has_parts = is_container || fills + node.shown_strokes().count() > 1;
    let is_mixed = node.opacity < 1.0 || node.blend != BlendMode::Normal;
    let is_solid = |fill: &Fill| matches!(fill.paint, Paint::Solid(_));
    is_mask
        || (is_mixed && has_parts)
        || node.shown_effects().next().is_some()
        || mixes_inside(node)
        || node.shown_fills().any(|fill| is_clear_gradient(fill, node))
        || !node.shown_strokes().all(|stroke| is_solid(&stroke.fill))
}

/// Whether something shines through a gradient.
fn is_clear_gradient(fill: &Fill, node: &Node) -> bool {
    fill.paint.gradient().is_some_and(|gradient| {
        let mut stops = gradient.stops.iter();
        node.opacity * fill.opacity < 1.0 || stops.any(|stop| stop.color.0[3] < 255)
    })
}
