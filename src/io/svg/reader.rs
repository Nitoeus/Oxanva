//! Walks through the elements and turns them into items.

use std::collections::HashMap;
use std::sync::Arc;

use tiny_skia::Transform;

use super::css::Sheet;
use super::style::Style;
use super::values::{length, numbers, transform};
use super::xml::Element;
use crate::model::{Bounds, Constraints, GroupLayout, Id, ImageAsset, Node, NodeKind};

/// Files with more elements would not be usable, and `use` makes it easy to
/// write tiny files with billions.
const MAX_ELEMENTS: usize = 100_000;
const MAX_DEPTH: usize = 64;

pub struct Reader<'a> {
    pub sheet: Sheet<'a>,
    ids: HashMap<&'a str, &'a Element>,
    pub pictures: Vec<ImageAsset>,
    /// Pictures by the text of their link.
    pub known_pictures: HashMap<&'a str, Id>,
    /// Installed fonts, once a text needs them.
    pub fonts: Option<Vec<String>>,
    pub simplified: bool,
    count: usize,
}

/// What an element gets from the elements around it.
#[derive(Clone)]
pub struct Context<'a> {
    /// Maps to the coordinates of the whole drawing.
    pub transform: Transform,
    pub style: Style<'a>,
    /// Percentages are taken of this size.
    pub viewport: [f32; 2],
    /// Inside a clip path, where only outlines matter.
    pub is_cutout: bool,
    pub depth: usize,
}

impl Context<'_> {
    pub fn new(transform: Transform, viewport: [f32; 2]) -> Self {
        Self {
            transform,
            style: Style::default(),
            viewport,
            is_cutout: false,
            depth: 0,
        }
    }

    /// The length that percentages without a direction are taken of.
    pub fn diagonal(&self) -> f32 {
        let [width, height] = self.viewport;
        width.hypot(height) / std::f32::consts::SQRT_2
    }

    /// How much larger things get in the drawing.
    pub fn scale(&self) -> f32 {
        let t = self.transform;
        (t.sx * t.sy - t.kx * t.ky).abs().sqrt()
    }

    /// Reads a length attribute.
    pub fn measure(&self, element: &Element, name: &str, whole: f32) -> Option<f32> {
        length(element.attribute(name)?, whole, self.style.font.size)
    }

    /// Reads the attributes for a position or size.
    pub fn pair(&self, element: &Element, names: [&str; 2]) -> [f32; 2] {
        [0, 1].map(|axis| {
            let value = self.measure(element, names[axis], self.viewport[axis]);
            value.unwrap_or(0.0)
        })
    }
}

pub fn view_box(element: &Element) -> Option<Bounds> {
    match numbers(element.attribute("viewBox")?)[..] {
        [x, y, width, height] if width > 0.0 && height > 0.0 => {
            Some(Bounds::new(x, y, width, height))
        }
        _ => None,
    }
}

/// Fits the content of an `svg` or `symbol` into `size`. Returns the transform
/// and the size that percentages inside it are taken of. Without a view box,
/// the content grows by `scale`.
pub fn view(element: &Element, size: [f32; 2], scale: f32) -> (Transform, [f32; 2]) {
    let Some(area) = view_box(element) else {
        let transform = Transform::from_scale(scale, scale);
        return (transform, size.map(|side| side / scale));
    };
    let inner = [area.width, area.height];
    let mut scales = [size[0] / inner[0], size[1] / inner[1]];
    let ratio = element
        .attribute("preserveAspectRatio")
        .unwrap_or("xMidYMid");
    if !ratio.trim().starts_with("none") {
        let same = if ratio.contains("slice") {
            scales[0].max(scales[1])
        } else {
            scales[0].min(scales[1])
        };
        scales = [same; 2];
    }
    let share = |start, end| match () {
        () if ratio.contains(start) => 0.0,
        () if ratio.contains(end) => 1.0,
        () => 0.5,
    };
    let shares = [share("xMin", "xMax"), share("YMin", "YMax")];
    let [x, y] = [0, 1].map(|axis| (size[axis] - inner[axis] * scales[axis]) * shares[axis]);
    let transform = Transform::from_translate(x, y)
        .pre_scale(scales[0], scales[1])
        .pre_translate(-area.x, -area.y);
    (transform, inner)
}

/// A group whose children keep the coordinates of the drawing. The layout
/// gives it its size later.
pub fn group(name: &str, children: Vec<Node>, mask: bool) -> Node {
    let children = children.into_iter().map(|mut child| {
        child.constraints = Constraints::SCALE;
        Arc::new(child)
    });
    let kind = NodeKind::Group {
        children: children.collect(),
        layout: GroupLayout::Free,
        mask,
    };
    Node::new(0, name, Bounds::default(), kind)
}

impl<'a> Reader<'a> {
    pub fn new(root: &'a Element, css: &'a str) -> Self {
        let mut ids = HashMap::new();
        let mut open = vec![root];
        while let Some(element) = open.pop() {
            if let Some(id) = element.attribute("id") {
                ids.entry(id).or_insert(element);
            }
            open.extend(element.elements());
        }
        let (sheet, is_complete) = Sheet::parse(css);
        let mut reader = Self {
            sheet,
            ids,
            pictures: Vec::new(),
            known_pictures: HashMap::new(),
            fonts: None,
            simplified: false,
            count: 0,
        };
        if !is_complete {
            reader.simplify("a style rule is not supported");
        }
        reader
    }

    /// Remembers that the drawing will not look exactly like the file.
    pub fn simplify(&mut self, reason: &str) {
        if !self.simplified {
            log::info!("the SVG file is simplified: {reason}");
        }
        self.simplified = true;
    }

    pub fn find(&self, id: &str) -> Option<&'a Element> {
        self.ids.get(id).copied()
    }

    /// The element that `href` points to.
    pub fn linked_element(&self, element: &'a Element) -> Option<&'a Element> {
        self.find(element.attribute("href")?.trim().strip_prefix('#')?)
    }

    /// Returns `None` for elements that draw nothing.
    pub fn element(
        &mut self,
        element: &'a Element,
        parent: &Context<'a>,
    ) -> Result<Option<Node>, String> {
        self.count += 1;
        if self.count > MAX_ELEMENTS {
            return Err("the file has too many elements".to_owned());
        }
        if parent.depth >= MAX_DEPTH {
            self.simplify("elements are nested too deeply");
            return Ok(None);
        }
        let declared = self.sheet.declared(element);
        let own = declared.get("transform").filter(|text| *text != "none");
        let own = transform(own.unwrap_or_default());
        let mut context = Context {
            // The place of the outermost element is already known.
            transform: parent.transform.pre_concat(own),
            style: parent.style.inherited(&declared, parent.diagonal()),
            depth: parent.depth + 1,
            ..*parent
        };
        let node = match &*element.name {
            "svg" => {
                if parent.depth > 0 {
                    let size = [0, 1].map(|axis| {
                        let whole = parent.viewport[axis];
                        let side = parent.measure(element, ["width", "height"][axis], whole);
                        side.unwrap_or(whole)
                    });
                    self.enter(element, size, &mut context);
                }
                self.children(element, &context)?
            }
            "g" | "a" => self.children(element, &context)?,
            "switch" => {
                let mut found = None;
                for child in element.elements() {
                    found = self.element(child, &context)?;
                    if found.is_some() {
                        break;
                    }
                }
                found
            }
            "use" => self.reference(element, context.clone())?,
            "text" => self.text(element, &context),
            "image" => self.image(element, &context),
            "foreignObject" => {
                self.simplify("web content inside the file is not supported");
                None
            }
            _ => self.shape(element, &context),
        };
        match node {
            Some(node) => self.finish(node, element, &declared, &context),
            None => Ok(None),
        }
    }

    pub fn children(
        &mut self,
        element: &'a Element,
        context: &Context<'a>,
    ) -> Result<Option<Node>, String> {
        let mut nodes = Vec::new();
        for child in element.elements() {
            nodes.extend(self.element(child, context)?);
        }
        Ok(match nodes.len() {
            // Groups around a single item would only be in the way.
            0 | 1 => nodes.pop(),
            _ => Some(group("Group", nodes, false)),
        })
    }

    /// Moves into an inner drawing with its own coordinates.
    fn enter(&mut self, element: &'a Element, size: [f32; 2], context: &mut Context<'a>) {
        let [x, y] = context.pair(element, ["x", "y"]);
        let (inner, viewport) = view(element, size, 1.0);
        let place = context.transform.pre_translate(x, y);
        context.transform = place.pre_concat(inner);
        context.viewport = viewport;
    }

    fn reference(
        &mut self,
        element: &'a Element,
        mut context: Context<'a>,
    ) -> Result<Option<Node>, String> {
        let Some(target) = self.linked_element(element) else {
            self.simplify("a used element does not exist");
            return Ok(None);
        };
        let [x, y] = context.pair(element, ["x", "y"]);
        context.transform = context.transform.pre_translate(x, y);
        if target.name != "symbol" {
            return self.element(target, &context);
        }
        let size = [0, 1].map(|axis| {
            let whole = context.viewport[axis];
            let side = context.measure(element, ["width", "height"][axis], whole);
            side.unwrap_or(whole)
        });
        let declared = self.sheet.declared(target);
        context.style = context.style.inherited(&declared, context.diagonal());
        self.enter(target, size, &mut context);
        self.children(target, &context)
    }
}
