//! Pages that follow the size of the window.
//!
//! The anchors of the layers say how they behave when an artboard changes its
//! size. A page whose layers only use the default keeps its size and is centered.

use super::*;

/// Wider artboards are not made for phones.
const PHONE: f32 = 600.0;
/// The width of a usual phone in CSS pixels.
const PHONE_SCREEN: f32 = 400.0;
/// How much wider than designed a page for phones becomes.
const GROWTH: f32 = 1.25;
/// Space kept beside layers on the left, if the design has that much.
const GUTTER: f32 = 24.0;

pub(super) struct Fluid {
    /// Below this width, layers would be cut off or lie on each other.
    pub min_width: f32,
    max_width: Option<f32>,
    /// Whether it also grows with the height of the window.
    is_tall: bool,
}

/// Only what is seen and stays in its place counts.
fn shown(board: &Artboard) -> impl Iterator<Item = &Node> {
    let nodes = board.nodes.iter().map(Arc::as_ref);
    nodes.filter(|node| node.visible)
}

/// Fills the whole side of its parent, like a background.
fn spans(start: f32, size: f32, parent: f32) -> bool {
    start <= 0.5 && start + size >= parent - 0.5
}

impl Fluid {
    pub fn of(board: &Artboard) -> Option<Self> {
        let width = board.bounds.width;
        if !shown(board).any(|node| node.constraints.horizontal != Anchor::Start) {
            return None;
        }
        let is_filled = shown(board).any(|node| spans(node.bounds.x, node.bounds.width, width));
        Some(Self {
            min_width: min_width(&board.nodes, width).ceil(),
            max_width: if width <= PHONE {
                Some((width * GROWTH).round())
            } else {
                // Without a background from side to side, more width would only
                // tear the layers apart.
                (!is_filled).then_some(width)
            },
            is_tall: shown(board).any(|node| node.constraints.vertical != Anchor::Start),
        })
    }

    /// How wide phones have to make the page. They shrink it as a whole then.
    /// `None` if it works in its real size.
    pub fn viewport(&self) -> Option<f32> {
        (self.min_width > PHONE_SCREEN).then_some(self.min_width)
    }

    pub fn rules(&self, height: f32) -> Vec<String> {
        let mut rules = vec![
            "width: 100%".to_owned(),
            format!("min-width: {}", px(self.min_width)),
        ];
        rules.extend(
            self.max_width
                .map(|width| format!("max-width: {}", px(width))),
        );
        rules.push(if self.is_tall {
            format!("min-height: max({}, 100vh)", px(height))
        } else {
            format!("height: {}", px(height))
        });
        rules
    }

    /// Backgrounds keep filling the page, even if nobody anchored them.
    pub fn adapt(&self, board: &Artboard) -> Vec<Arc<Node>> {
        let [width, height] = [board.bounds.width, board.bounds.height];
        let nodes = board.nodes.iter().map(|node| {
            let can_stretch = match &node.kind {
                NodeKind::Rectangle { .. } | NodeKind::Image(_) => true,
                NodeKind::Group { layout, mask, .. } => *layout == GroupLayout::Free && !mask,
                _ => false,
            };
            if !can_stretch || node.rotation != 0.0 {
                return Arc::clone(node);
            }
            let mut node = Arc::clone(node);
            let (area, anchors) = (node.bounds, node.constraints);
            if anchors.horizontal == Anchor::Start && spans(area.x, area.width, width) {
                Arc::make_mut(&mut node).constraints.horizontal = Anchor::Stretch;
            }
            if anchors.vertical == Anchor::Start && spans(area.y, area.height, height) {
                Arc::make_mut(&mut node).constraints.vertical = Anchor::Stretch;
            }
            node
        });
        nodes.collect()
    }
}

/// How narrow a container can get. At most as wide as it was designed.
fn min_width(nodes: &[Arc<Node>], width: f32) -> f32 {
    // What reaches beyond the edges is decoration that may be cut off.
    let inside: Vec<&Node> = nodes
        .iter()
        .map(Arc::as_ref)
        .filter(|node| node.visible && node.bounds.x >= -0.5)
        .filter(|node| node.bounds.right() <= width + 0.5)
        .collect();
    let mut needed: f32 = 0.0;
    for node in &inside {
        needed = needed.max(room(node, width));
    }
    // Layers on the left and on the right move towards each other.
    let anchored = |anchor: Anchor| {
        let nodes = inside.iter();
        nodes.filter(move |node| node.constraints.horizontal == anchor)
    };
    for left in anchored(Anchor::Start) {
        for right in anchored(Anchor::End) {
            let (a, b) = (left.bounds, right.bounds);
            let is_beside = a.y < b.bottom() && b.y < a.bottom() && a.right() <= b.x;
            if is_beside {
                needed = needed.max(a.right() + width - b.x);
            }
        }
    }
    needed.min(width)
}

/// The width that one node asks from its container.
fn room(node: &Node, width: f32) -> f32 {
    let area = node.bounds;
    let end = width - area.right();
    let is_plain = matches!(
        node.kind,
        NodeKind::Rectangle { .. } | NodeKind::Ellipse { .. } | NodeKind::Image(_)
    );
    match node.constraints.horizontal {
        // A background is stretched instead.
        Anchor::Start if is_plain && spans(area.x, area.width, width) => 0.0,
        Anchor::Start => area.right() + end.clamp(0.0, GUTTER),
        Anchor::End => area.width + end,
        Anchor::Center => {
            let middle = width / 2.0;
            2.0 * (area.x - middle).abs().max((area.right() - middle).abs())
        }
        Anchor::Stretch => {
            let inside = match &node.kind {
                _ if is_plain => 0.0,
                NodeKind::Text(content) if !content.auto_size => {
                    area.width.min(8.0 * content.font_size)
                }
                NodeKind::Group {
                    children,
                    layout: GroupLayout::Free,
                    ..
                } => min_width(children, area.width),
                _ => area.width,
            };
            area.x + end + inside
        }
        Anchor::Scale if is_plain => 0.0,
        // Text does not get smaller together with its box.
        Anchor::Scale => width / 2.0,
    }
}
