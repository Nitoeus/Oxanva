//! What links do: showing screens, overlays and states.

use std::sync::Arc;

use crate::model::{Action, Artboard, Document, Id, Link, Transition, Trigger};

use super::{Change, Overlay, Player, Running};

impl Player {
    /// Runs the first link of the innermost of `sources` that has one.
    pub(super) fn fire(
        &mut self,
        document: &Document,
        trigger: &Trigger,
        sources: &[Id],
        now: f64,
    ) -> bool {
        let link = sources.iter().find_map(|source| {
            let mut links = document.links.iter();
            links.find(|link| link.source == *source && link.trigger == *trigger)
        });
        if let Some(link) = link {
            self.run(document, link, now);
        }
        link.is_some()
    }

    pub(super) fn run(&mut self, document: &Document, link: &Link, now: f64) {
        let before = self.screen(document);
        let seconds = f64::from(link.duration_ms) / 1000.0;
        let mut change = Change::Screen;
        match link.action {
            Action::Navigate(board) => {
                if board == self.board && self.overlays.is_empty() {
                    return;
                }
                if board != self.board {
                    self.visited.push(self.board);
                }
                self.show(board);
            }
            Action::Overlay(board) => {
                let is_open = |overlay: &Overlay| overlay.board == board;
                if board == self.board || self.overlays.iter().any(is_open) {
                    return;
                }
                self.overlays.push(Overlay {
                    board,
                    transition: link.transition,
                    seconds,
                });
                self.scrolled.remove(&board);
                self.enter();
                change = Change::OverlayIn;
            }
            Action::Back if !self.overlays.is_empty() => {
                self.close_overlay(document, now);
                return;
            }
            Action::Back => match self.visited.pop() {
                Some(board) => self.show(board),
                None => return,
            },
            Action::SetState(state) => {
                self.states.insert(link.source, state);
            }
        }
        self.animate(before, link.transition, seconds, change, now);
    }

    pub(super) fn close_overlay(&mut self, document: &Document, now: f64) {
        let before = self.screen(document);
        if let Some(overlay) = self.overlays.pop() {
            self.enter();
            let Overlay {
                transition,
                seconds,
                ..
            } = overlay;
            self.animate(before, transition, seconds, Change::OverlayOut, now);
        }
    }

    fn animate(
        &mut self,
        from: Option<Arc<Artboard>>,
        kind: Transition,
        seconds: f64,
        change: Change,
        now: f64,
    ) {
        if let Some(from) = from
            && kind != Transition::None
            && seconds > 0.0
        {
            self.running = Some(Running {
                from,
                kind,
                change,
                started: now,
                seconds,
            });
        }
    }

    /// Another artboard is in front now.
    fn enter(&mut self) {
        self.hovered.clear();
        self.since = None;
    }

    fn show(&mut self, board: Id) {
        self.board = board;
        self.enter();
        self.overlays.clear();
        self.states.clear();
        self.scrolled.clear();
        self.timed.clear();
    }
}
