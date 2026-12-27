//! Text. Every part with its own place becomes a text item.

use super::css::Declared;
use super::reader::{Context, Reader, group};
use super::shapes::straight;
use super::style::{Ink, Style};
use super::values::{length, numbers};
use super::xml::{Child, Element};
use crate::model::{
    Bounds, Color, LetterLook, Node, NodeKind, TextAlign, TextContent, geometry_map,
};
use crate::text::{font_families, shape};

struct Run<'a> {
    text: String,
    style: Style<'a>,
    /// Where a new line of text starts.
    start: [Option<f32>; 2],
    shift: [f32; 2],
}

impl<'a> Run<'a> {
    /// The one color of the letters, if they have one.
    fn color(&self) -> Option<Color> {
        let color = match self.style.fill {
            Ink::Color(color) => color,
            Ink::Current => self.style.color,
            Ink::None | Ink::Link(..) => return None,
        };
        let alpha = f32::from(color.0[3]) * self.style.fill_opacity;
        Some(color.with_alpha(alpha.round() as u8))
    }

    /// Whether both are painted in the same way.
    fn is_painted_like(&self, other: &Self) -> bool {
        match (self.color(), other.color()) {
            (None, None) => {
                self.style.fill == other.style.fill
                    && self.style.fill_opacity == other.style.fill_opacity
            }
            (own, others) => own == others,
        }
    }

    /// Whether this part can follow another one in the same text item.
    fn continues(&self, first: &Self) -> bool {
        let (own, others) = (&self.style, &first.style);
        self.start == [None; 2]
            && self.shift == [0.0; 2]
            && own.stroke == Ink::None
            && others.stroke == Ink::None
            && own.is_hidden == others.is_hidden
            && own.font.case == others.font.case
            && own.font.drop == others.font.drop
            && (self.is_painted_like(first) || self.color().is_some() && others.fill != Ink::None)
    }
}

/// Space at the start and double spaces are not shown.
struct Spaces {
    is_open: bool,
}

impl Spaces {
    fn clean(&mut self, text: &str, keeps_space: bool) -> String {
        let mut result = String::new();
        for c in text.chars().filter(|c| *c != '\r') {
            let c = if c.is_ascii_whitespace() { ' ' } else { c };
            if c != ' ' || self.is_open || keeps_space {
                result.push(c);
            }
            self.is_open = c != ' ';
        }
        result
    }
}

impl<'a> Reader<'a> {
    pub(super) fn text(&mut self, element: &'a Element, context: &Context<'a>) -> Option<Node> {
        let mut runs = Vec::new();
        let mut spaces = Spaces { is_open: false };
        self.runs(element, &context.style, context, &mut spaces, &mut runs);
        let mut nodes = Vec::new();
        let mut cursor = [0.0; 2];
        let mut rest = &mut runs[..];
        while !rest.is_empty() {
            // Parts up to the next one with a place of its own are aligned
            // together.
            let next = rest.iter().skip(1).position(|run| run.start[0].is_some());
            let (line, after) = rest.split_at_mut(next.map_or(rest.len(), |at| at + 1));
            rest = after;
            self.line(line, context, &mut cursor, &mut nodes);
        }
        match nodes.len() {
            0 | 1 => nodes.pop(),
            _ => Some(group("Text", nodes, false)),
        }
    }

    fn runs(
        &mut self,
        element: &'a Element,
        style: &Style<'a>,
        context: &Context<'a>,
        spaces: &mut Spaces,
        runs: &mut Vec<Run<'a>>,
    ) {
        let mut start = [None; 2];
        let mut shift = [0.0; 2];
        for axis in 0..2 {
            let whole = context.viewport[axis];
            let mut first = |name: &str| {
                let text = element.attribute(name)?;
                if numbers(text).len() > 1 {
                    self.simplify("letters with their own places are not supported");
                }
                let first = text.split([',', ' ']).find(|part| !part.is_empty())?;
                length(first, whole, style.font.size)
            };
            start[axis] = first(["x", "y"][axis]);
            shift[axis] = first(["dx", "dy"][axis]).unwrap_or(0.0);
        }
        if start[0].is_some() {
            spaces.is_open = false;
        }
        let first = runs.len();
        for child in &element.children {
            match child {
                Child::Text(text) => {
                    let text = spaces.clean(text, style.font.keeps_space);
                    if !text.is_empty() {
                        runs.push(Run {
                            text,
                            style: style.clone(),
                            start: [None; 2],
                            shift: [0.0; 2],
                        });
                    }
                }
                Child::Element(inner) if matches!(&*inner.name, "tspan" | "a") => {
                    let declared: Declared<'a> = self.sheet.declared(inner);
                    if declared.get("display") != Some("none") {
                        let style = style.inherited(&declared, context.diagonal());
                        self.runs(inner, &style, context, spaces, runs);
                    }
                }
                Child::Element(inner) if inner.name == "textPath" => {
                    self.simplify("text on a path is not supported");
                }
                Child::Element(_) => {}
            }
        }
        // The place belongs to the first part inside the element.
        if let Some(run) = runs.get_mut(first) {
            for axis in 0..2 {
                run.start[axis] = run.start[axis].or(start[axis]);
                run.shift[axis] += shift[axis];
            }
        }
    }

    fn line(
        &mut self,
        line: &mut [Run<'a>],
        context: &Context<'a>,
        cursor: &mut [f32; 2],
        nodes: &mut Vec<Node>,
    ) {
        if let Some(last) = line.last_mut().filter(|run| !run.style.font.keeps_space) {
            last.text.truncate(last.text.trim_end().len());
        }
        let [Some(first), ..] = [line.first()] else {
            return;
        };
        let align = first.style.font.align;
        let scale = context.scale();
        if scale <= 0.0 {
            return;
        }
        // Only the first part of an item has a place of its own.
        let mut items: Vec<Vec<&Run<'a>>> = Vec::new();
        for run in &*line {
            match items.last_mut() {
                Some(item) if run.continues(item[0]) => item.push(run),
                _ => items.push(vec![run]),
            }
        }
        let is_single = items.len() == 1;
        let parts: Vec<_> = items
            .iter()
            .map(|runs| {
                let mut content = self.item(runs, scale, context.is_cutout);
                if is_single {
                    content.align = align;
                }
                let shaped = shape(&content, 0.0);
                (runs[0], content, shaped)
            })
            .collect();
        let widths = parts.iter().map(|(_, _, shaped)| shaped.size[0] / scale);
        let mut before = widths.sum::<f32>() * align.share();
        for (run, content, shaped) in parts {
            for axis in 0..2 {
                cursor[axis] = run.start[axis].unwrap_or(cursor[axis]) + run.shift[axis];
            }
            cursor[0] -= std::mem::take(&mut before);
            let size = shaped.size.map(|side| side / scale);
            let font = &run.style.font;
            let top = cursor[1] + font.drop * font.size - shaped.baseline / scale;
            let area = Bounds::new(cursor[0], top, size[0], size[1]);
            cursor[0] += size[0];
            if content.text.trim().is_empty() {
                continue;
            }
            let center = geometry_map(context.transform, area.center());
            let bounds = Bounds::new(
                center[0] - shaped.size[0] / 2.0,
                center[1] - shaped.size[1] / 2.0,
                shaped.size[0],
                shaped.size[1],
            );
            let name = content.text.trim().chars().take(40).collect::<String>();
            let mut node = Node::new(0, &name, bounds, NodeKind::Text(content));
            node.rotation = self.turn(context);
            let context = Context {
                style: run.style.clone(),
                ..context.clone()
            };
            nodes.extend(self.painted(node, area, &context));
        }
    }

    /// Text can be turned and scaled, but not slanted.
    fn turn(&mut self, context: &Context<'a>) -> f32 {
        let t = context.transform;
        let straight = straight(t);
        let is_even = straight.is_some_and(|(_, s)| (s[0] - s[1]).abs() <= 0.02 * s[0].max(s[1]));
        if !is_even || t.sx * t.sy - t.kx * t.ky < 0.0 {
            self.simplify("a text is mirrored or slanted");
        }
        straight.map_or(0.0, |(rotation, _)| rotation)
    }

    /// One text from parts that only differ in the look of their letters.
    fn item(&mut self, runs: &[&Run<'a>], scale: f32, is_cutout: bool) -> TextContent {
        let first = runs[0];
        let text: String = runs.iter().map(|run| run.text.as_str()).collect();
        let mut content = self.content(&first.style, &text, scale);
        let mut start = first.text.len();
        for run in &runs[1..] {
            let end = start + run.text.len();
            let own = self.content(&run.style, "", scale);
            // Colors do not matter for a shape that cuts others.
            let has_color = !is_cutout && !run.is_painted_like(first);
            let look = LetterLook {
                font_family: Some(own.font_family),
                font_size: Some(own.font_size),
                font_weight: Some(own.font_weight),
                letter_spacing: Some(own.letter_spacing),
                italic: Some(own.italic),
                underline: Some(own.underline),
                strikethrough: Some(own.strikethrough),
                color: run.color().filter(|_| has_color),
                color_style: None,
            };
            content.restyle(Some(start..end), &look);
            start = end;
        }
        content
    }

    fn content(&mut self, style: &Style<'a>, text: &str, scale: f32) -> TextContent {
        let font = &style.font;
        TextContent {
            font_family: self.family(font.families),
            font_weight: font.weight,
            letter_spacing: font.letter_spacing * scale,
            italic: font.italic,
            underline: font.underline,
            strikethrough: font.strikethrough,
            case: font.case,
            align: TextAlign::Left,
            ..TextContent::new(text, (font.size * scale).max(0.1))
        }
    }

    /// The first installed font of a list.
    fn family(&mut self, families: &str) -> String {
        let installed = self.fonts.get_or_insert_with(font_families);
        let mut names = families
            .split(',')
            .map(|name| name.trim().trim_matches(['"', '\'']));
        let found = names.find_map(|name| match name {
            // The same fonts that browsers use here.
            "sans-serif" => Some("Arial"),
            "system-ui" | "ui-sans-serif" => Some("Segoe UI"),
            "serif" => Some("Times New Roman"),
            "monospace" => Some("Consolas"),
            _ => {
                let mut installed = installed.iter();
                let found = installed.find(|known| known.eq_ignore_ascii_case(name));
                found.map(String::as_str)
            }
        });
        if let Some(found) = found {
            return found.to_owned();
        }
        self.simplify("a font is not installed");
        // The name is kept, so the text looks right where the font exists.
        let first = families.split(',').next().unwrap_or_default();
        first.trim().trim_matches(['"', '\'']).to_owned()
    }
}
