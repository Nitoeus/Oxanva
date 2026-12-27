//! Plays a prototype: which screen is shown, component states and links.

mod area;
mod links;
mod screen;

use std::collections::HashMap;
use std::sync::Arc;

use crate::model::{Artboard, Document, Id, State, Transition, Trigger};

use area::{node_in, nodes_under, scroll_limits};
use screen::{shade_id, visible_height};

pub struct Player {
    board: Id,
    /// Artboards on top of the screen, the last one in front.
    overlays: Vec<Overlay>,
    /// Screens to return to.
    visited: Vec<Id>,
    /// States that links have switched to.
    states: HashMap<Id, State>,
    /// How far artboards and the content of scroll areas have been moved.
    scrolled: HashMap<Id, [f32; 2]>,
    running: Option<Running>,
    hovered: Vec<Id>,
    is_pressed: bool,
    /// When the front artboard appeared; `None` until the next tick.
    since: Option<f64>,
    /// Timed links that have run on this screen.
    timed: Vec<Id>,
}

struct Overlay {
    board: Id,
    /// How it came in, which is also how it leaves.
    transition: Transition,
    seconds: f64,
}

/// A transition in progress.
pub struct Running {
    pub from: Arc<Artboard>,
    pub kind: Transition,
    pub change: Change,
    started: f64,
    seconds: f64,
}

/// What a transition is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Screen,
    OverlayIn,
    OverlayOut,
}

impl Player {
    /// Starts at the prototype's first screen, or at `board` if given.
    pub fn new(document: &Document, board: Option<Id>) -> Option<Self> {
        let first = document.artboards.first()?.id;
        let start = board.or(document.start).unwrap_or(first);
        Some(Self {
            board: document
                .artboards
                .iter()
                .find(|b| b.id == start)
                .map_or(first, |board| board.id),
            overlays: Vec::new(),
            visited: Vec::new(),
            states: HashMap::new(),
            scrolled: HashMap::new(),
            running: None,
            hovered: Vec::new(),
            is_pressed: false,
            since: None,
            timed: Vec::new(),
        })
    }

    /// Moves to an existing screen if the current one was deleted.
    pub fn keep_valid(&mut self, document: &Document) -> bool {
        let exists = |id: Id| document.artboards.iter().any(|board| board.id == id);
        self.visited.retain(|id| exists(*id));
        self.overlays.retain(|overlay| exists(overlay.board));
        if !exists(self.board) {
            match Self::new(document, None) {
                Some(player) => *self = player,
                None => return false,
            }
        }
        true
    }

    /// The artboard that reacts to keys, wheel and time.
    fn front(&self) -> Id {
        self.overlays
            .last()
            .map_or(self.board, |overlay| overlay.board)
    }

    /// The running transition and its progress from 0.0 to 1.0.
    pub fn transition(&mut self, now: f64) -> Option<(&Running, f32)> {
        let is_done = self
            .running
            .as_ref()
            .is_some_and(|running| now >= running.started + running.seconds);
        if is_done {
            self.running = None;
        }
        self.running.as_ref().map(|running| {
            let t = ((now - running.started) / running.seconds).clamp(0.0, 1.0) as f32;
            // Start and end gently.
            (running, t * t * (3.0 - 2.0 * t))
        })
    }

    /// Follows the pointer, given in screen coordinates of the artboard.
    /// Hover links fire once when the pointer enters.
    pub fn point_at(&mut self, document: &Document, point: Option<[f32; 2]>, down: bool, now: f64) {
        self.is_pressed = down;
        let under = match (point, self.screen(document)) {
            (Some(point), Some(board)) if self.running.is_none() => nodes_under(&board, point),
            (Some(_), _) => return,
            _ => Vec::new(),
        };
        let entered: Vec<Id> = under
            .iter()
            .filter(|id| !self.hovered.contains(id))
            .copied()
            .collect();
        self.hovered = under;
        self.fire(document, &Trigger::Hover, &entered, now);
    }

    /// Scrolls the innermost area under the pointer that can still move that
    /// way, or else the artboard. `delta` is in units of the artboard.
    pub fn scroll(&mut self, document: &Document, delta: [f32; 2]) {
        let Some(screen) = self.screen(document) else {
            return;
        };
        for id in &self.hovered {
            let Some(node) = node_in(&screen.nodes, *id).filter(|node| node.scroll.is_on()) else {
                continue;
            };
            let old = self.scrolled.get(id).copied().unwrap_or_default();
            let Some(limits) = scroll_limits(node, old) else {
                continue;
            };
            let can_move = [node.scroll.horizontal, node.scroll.vertical];
            let new = std::array::from_fn(|axis| {
                let [first, last] = limits[axis];
                if can_move[axis] {
                    (old[axis] + delta[axis]).clamp(first, last)
                } else {
                    old[axis]
                }
            });
            if new != old {
                self.scrolled.insert(*id, new);
                return;
            }
        }
        let front = self.front();
        let hidden = document.board(front).and_then(|board| {
            let height = visible_height(board)?;
            Some(board.bounds.height - height)
        });
        if let Some(hidden) = hidden {
            let [_, y] = self.scrolled.get(&front).copied().unwrap_or_default();
            let y = (y + delta[1]).clamp(0.0, hidden);
            self.scrolled.insert(front, [0.0, y]);
        }
    }

    pub fn click(&mut self, document: &Document, now: f64) {
        let is_outside = self.overlays.last().is_some_and(|overlay| {
            let shade = shade_id(overlay.board);
            self.hovered.first() == Some(&shade)
        });
        if is_outside {
            self.close_overlay(document, now);
            return;
        }
        let under = self.hovered.clone();
        self.fire(document, &Trigger::Click, &under, now);
    }

    /// Whether a click at the pointer's place would do something.
    pub fn is_clickable(&self, document: &Document) -> bool {
        let mut links = document.links.iter();
        links.any(|link| link.trigger == Trigger::Click && self.hovered.contains(&link.source))
    }

    /// Everything on the front artboard.
    fn sources(&self, document: &Document) -> Vec<Id> {
        let mut nodes = Vec::new();
        if let Some(board) = document.board(self.front()) {
            for node in &board.nodes {
                node.walk(&mut |node| nodes.push(node.id));
            }
        }
        nodes
    }

    /// Runs a key or gamepad link anywhere on the screen. Returns whether there
    /// was one.
    pub fn press(&mut self, document: &Document, trigger: &Trigger, now: f64) -> bool {
        if self.running.is_some() {
            return false;
        }
        let nodes = self.sources(document);
        self.fire(document, trigger, &nodes, now)
    }

    /// Runs timed links that are due. Returns the seconds until the next one.
    pub fn tick(&mut self, document: &Document, now: f64) -> Option<f64> {
        let is_timed = |trigger: &Trigger| matches!(trigger, Trigger::After(_));
        if !document.links.iter().any(|link| is_timed(&link.trigger)) {
            return None;
        }
        let since = *self.since.get_or_insert(now);
        let sources = self.sources(document);
        let waiting = document.links.iter().filter_map(|link| match link.trigger {
            Trigger::After(ms) if sources.contains(&link.source) => {
                let is_new = !self.timed.contains(&link.id);
                is_new.then(|| (since + f64::from(ms) / 1000.0, link))
            }
            _ => None,
        });
        let (due, link) = waiting.min_by(|a, b| a.0.total_cmp(&b.0))?;
        if now < due {
            return Some(due - now);
        }
        self.timed.push(link.id);
        self.run(document, link, now);
        Some(0.0)
    }
}

#[cfg(test)]
mod tests;
