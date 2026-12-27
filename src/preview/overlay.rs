//! Overlays that come in or leave. Only the overlay moves; the screen below it
//! just gets darker.

use std::sync::Arc;

use crate::model::{Artboard, Node, Transition};

/// Direction in which content moves, or `None` for transitions that fade.
pub fn direction(kind: Transition) -> Option<[f32; 2]> {
    match kind {
        Transition::SlideLeft => Some([-1.0, 0.0]),
        Transition::SlideRight => Some([1.0, 0.0]),
        Transition::SlideUp => Some([0.0, -1.0]),
        Transition::SlideDown => Some([0.0, 1.0]),
        Transition::None | Transition::Fade | Transition::AutoAnimate => None,
    }
}

/// `with` is the screen including the overlay, whose shade and content are the
/// last two nodes. `share` says how much of it has arrived, 0.0 to 1.0.
pub fn partly(with: &Artboard, kind: Transition, share: f32) -> Artboard {
    let mut board = with.clone();
    let size = [board.bounds.width, board.bounds.height];
    if let [.., shade, content] = board.nodes.as_mut_slice() {
        Arc::make_mut(shade).opacity *= share;
        let content: &mut Node = Arc::make_mut(content);
        match direction(kind) {
            Some([x, y]) => {
                // Start just outside the screen.
                let [dx, dy] = [x * size[0], y * size[1]].map(|way| way * (share - 1.0));
                content.bounds = content.bounds.translated(dx, dy);
            }
            None => content.opacity *= share,
        }
    }
    board
}
