//! What applies to whole elements: name, opacity, blending, filters, clip
//! paths and masks.

use super::css::Declared;
use super::reader::{Context, Reader, group};
use super::style::Style;
use super::values::{color, link, numbers, share, transform};
use super::xml::Element;
use crate::model::{BlendMode, Bounds, Color, Effect, EffectKind, GroupLayout, Node, NodeKind};

impl<'a> Reader<'a> {
    /// Gives the look of an element to the item made from it.
    pub(super) fn finish(
        &mut self,
        mut node: Node,
        element: &'a Element,
        declared: &Declared<'a>,
        context: &Context<'a>,
    ) -> Result<Option<Node>, String> {
        let effects = match declared.get("filter").filter(|text| *text != "none") {
            Some(filter) => self.effects(filter, context.scale()),
            None => Vec::new(),
        };
        let blend = declared.get("mix-blend-mode");
        let blend = BlendMode::ALL
            .into_iter()
            .find(|mode| Some(mode.css()) == blend);
        let blend = blend.unwrap_or_default();
        // Without a group of its own, an element shares the item with what is
        // inside it.
        let is_taken = !effects.is_empty() && !node.is_plain()
            || blend != BlendMode::Normal && node.blend != BlendMode::Normal;
        if is_taken {
            node = group("Group", vec![node], false);
        }
        node.effects.extend(effects);

        for name in ["clip-path", "mask"] {
            let target = declared.get(name).filter(|text| *text != "none");
            let Some(text) = target else {
                continue;
            };
            let Some(target) = link(text).and_then(|(id, _)| self.find(id)) else {
                self.simplify("a clip path is not supported");
                continue;
            };
            match self.cut(node, target, context)? {
                Some(cut) => node = cut,
                None => return Ok(None),
            }
        }

        if blend != BlendMode::Normal {
            node.blend = blend;
        }
        node.opacity *= declared.get("opacity").and_then(share).unwrap_or(1.0);
        node.visible &= declared.get("display") != Some("none");
        let names = ["label", "data-name", "id"];
        let mut names = names.iter().filter_map(|name| element.attribute(name));
        if let Some(name) = names.find(|name| !name.trim().is_empty()) {
            node.name = name.trim().to_owned();
        }
        Ok(Some(node))
    }

    /// Cuts an item by a `clipPath` or `mask`. `None` if nothing is left.
    fn cut(
        &mut self,
        mut node: Node,
        target: &'a Element,
        context: &Context<'a>,
    ) -> Result<Option<Node>, String> {
        let is_mask = target.name == "mask";
        let units = if is_mask {
            "maskContentUnits"
        } else {
            "clipPathUnits"
        };
        if target.attribute(units) == Some("objectBoundingBox") {
            self.simplify("a clip path in relative units is not supported");
            return Ok(Some(node));
        }
        let declared = self.sheet.declared(target);
        let own = transform(declared.get("transform").unwrap_or_default());
        let inner = Context {
            transform: context.transform.pre_concat(own),
            style: Style::default().inherited(&declared, context.diagonal()),
            is_cutout: !is_mask,
            ..context.clone()
        };
        let Some(shape) = self.children(target, &inner)? else {
            return Ok(None);
        };
        // Masks go by brightness, the app goes by opacity. White is the same
        // in both.
        if is_mask && declared.get("mask-type") != Some("alpha") && !is_white(&shape) {
            self.simplify("a mask uses other colors than white");
        }
        if is_useless(&shape, &node) {
            return Ok(Some(node));
        }
        let mut children = vec![shape];
        match &mut node.kind {
            NodeKind::Group {
                children: inner,
                layout: GroupLayout::Free,
                mask: false,
            } if node.effects.is_empty() && node.opacity >= 1.0 && node.visible => {
                children.extend(inner.drain(..).map(std::sync::Arc::unwrap_or_clone));
            }
            _ => children.push(node),
        }
        Ok(Some(group("Mask", children, true)))
    }

    /// Reads the shadows and blurs that design programs write as filters.
    fn effects(&mut self, filter: &str, scale: f32) -> Vec<Effect> {
        let mut effects = Vec::new();
        let Some(filter) = link(filter).and_then(|(id, _)| self.find(id)) else {
            self.simplify("a filter is not supported");
            return effects;
        };
        let mut offset = None;
        let mut blur = None;
        for step in filter.elements() {
            let number = |name| {
                let text = step.attribute(name)?;
                numbers(text).first().map(|value| value * scale)
            };
            let shift = [number("dx").unwrap_or(0.0), number("dy").unwrap_or(0.0)];
            match &*step.name {
                "feDropShadow" => {
                    let declared = self.sheet.declared(step);
                    let color = declared.get("flood-color").and_then(color);
                    let color = color.unwrap_or(Color::BLACK);
                    let opacity = declared.get("flood-opacity").and_then(share);
                    let alpha = f32::from(color.0[3]) * opacity.unwrap_or(1.0);
                    let size = number("stdDeviation").unwrap_or(0.0) * 2.0;
                    let color = color.with_alpha(alpha.round() as u8);
                    effects.push(Effect::shadow(color, shift, size));
                }
                "feOffset" => offset = Some(shift),
                "feGaussianBlur" => blur = number("stdDeviation"),
                "feColorMatrix" if step.attribute("in") == Some("SourceAlpha") => {}
                "feColorMatrix" if offset.is_some() || blur.is_some() => {
                    let values = numbers(step.attribute("values").unwrap_or_default());
                    let byte = |at: usize| {
                        let value = values.get(at).copied().unwrap_or(0.0);
                        (value.clamp(0.0, 1.0) * 255.0).round() as u8
                    };
                    let color = Color([byte(4), byte(9), byte(14), byte(18)]);
                    let shift = offset.take().unwrap_or_default();
                    let size = blur.take().unwrap_or(0.0) * 2.0;
                    effects.push(Effect::shadow(color, shift, size));
                }
                "feFlood" | "feBlend" | "feMerge" => {}
                "feComposite" if step.attribute("operator") == Some("out") => {}
                _ => self.simplify("a filter is only partly supported"),
            }
        }
        if let Some(size) = blur.filter(|size| *size > 0.0) {
            effects.push(Effect {
                size,
                ..Effect::new(EffectKind::LayerBlur)
            });
        }
        effects
    }
}

/// The area that an item covers in the drawing. Groups have no size yet.
fn extent(node: &Node) -> Option<Bounds> {
    let area = match &node.kind {
        NodeKind::Group {
            children,
            mask: true,
            ..
        } => extent(children.first()?)?,
        NodeKind::Group { children, .. } => {
            Bounds::union_all(children.iter().filter_map(|child| extent(child)))?
        }
        _ => {
            let strokes = node.strokes.iter().map(|stroke| stroke.width);
            let width = strokes.fold(0.0, f32::max);
            let own = node.local_box().transformed(node.transform());
            own.expanded(width / 2.0)
        }
    };
    let effects = node.effects.iter().map(|effect| {
        let [x, y] = effect.shift();
        area.translated(x, y).expanded(effect.reach())
    });
    Some(effects.fold(area, |all, effect| all.union(&effect)))
}
/// Programs often clip everything to the page, which changes nothing.
fn is_useless(shape: &Node, content: &Node) -> bool {
    let is_box = shape.kind == NodeKind::rectangle([0.0; 4])
        && shape.rotation == 0.0
        && shape.is_plain()
        && is_white(shape)
        && shape.fills.iter().all(|fill| fill.opacity >= 1.0);
    let area = shape.bounds.expanded(0.01);
    is_box
        && extent(content).is_some_and(|inner| {
            area.contains([inner.x, inner.y]) && area.contains([inner.right(), inner.bottom()])
        })
}

fn is_white(node: &Node) -> bool {
    let mut is_white = true;
    node.walk(&mut |node| {
        let strokes = node.strokes.iter().map(|stroke| &stroke.fill);
        for fill in node.fills.iter().chain(strokes) {
            let main = [fill.main_color()];
            let stops = fill.paint.gradient().map(|gradient| &gradient.stops);
            let stops = stops.into_iter().flatten().map(|stop| stop.color);
            is_white &= main
                .into_iter()
                .chain(stops)
                .all(|c| c.0[..3].iter().all(|v| *v > 250));
        }
        is_white &= !matches!(node.kind, NodeKind::Image(_));
    });
    is_white
}
