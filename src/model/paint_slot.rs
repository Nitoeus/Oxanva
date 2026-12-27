use super::{Fill, Node};

/// Where a paint sits on a node, counted from the bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PaintSlot {
    Fill(usize),
    Stroke(usize),
}

impl PaintSlot {
    pub fn of(self, node: &mut Node) -> Option<&mut Fill> {
        match self {
            Self::Fill(index) => node.fills.get_mut(index),
            Self::Stroke(index) => node.strokes.get_mut(index).map(|stroke| &mut stroke.fill),
        }
    }
}
