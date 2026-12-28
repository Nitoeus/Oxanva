use std::sync::Arc;

use super::Document;

/// Unlimited undo and redo. Every step is a whole document, but artboards and
/// nodes sit behind `Arc`, so a step only stores what changed.
pub struct History {
    past: Vec<Arc<Document>>,
    present: Arc<Document>,
    future: Vec<Arc<Document>>,
    /// The last edit's key while further edits may still join it.
    merge_key: Option<u64>,
    /// The document before the running gesture, such as a drag.
    gesture_base: Option<Arc<Document>>,
}

impl History {
    pub fn new(document: Document) -> Self {
        Self {
            past: Vec::new(),
            present: Arc::new(document),
            future: Vec::new(),
            merge_key: None,
            gesture_base: None,
        }
    }

    pub fn present(&self) -> &Arc<Document> {
        &self.present
    }

    /// Applies `change` as one undo step. Does nothing if the document ends up
    /// the same.
    pub fn edit(&mut self, change: impl FnOnce(&mut Document)) {
        self.end_gesture();
        self.merge_key = None;
        let next = changed(&self.present, change);
        if next != self.present {
            let previous = std::mem::replace(&mut self.present, next);
            self.push(previous);
        }
    }

    /// Like `edit`, but edits with the same `key` join into one step until
    /// `stop_merging` is called. For sliders and typing.
    pub fn edit_merged(&mut self, key: u64, change: impl FnOnce(&mut Document)) {
        if self.merge_key == Some(key) {
            self.present = changed(&self.present, change);
        } else {
            let steps = self.past.len();
            self.edit(change);
            if self.past.len() > steps {
                self.merge_key = Some(key);
            }
        }
    }

    pub fn stop_merging(&mut self) {
        self.merge_key = None;
    }

    /// Replaces the result of the running gesture. `change` always starts from
    /// the document as it was before the gesture.
    pub fn update_gesture(&mut self, change: impl FnOnce(&mut Document)) {
        let base = self
            .gesture_base
            .get_or_insert_with(|| Arc::clone(&self.present));
        self.present = changed(base, change);
    }

    /// Turns the gesture into one undo step.
    pub fn end_gesture(&mut self) {
        if let Some(base) = self.gesture_base.take()
            && base != self.present
        {
            self.merge_key = None;
            self.push(base);
        }
    }

    pub fn cancel_gesture(&mut self) {
        if let Some(base) = self.gesture_base.take() {
            self.present = base;
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn undo(&mut self) {
        self.end_gesture();
        self.merge_key = None;
        if let Some(previous) = self.past.pop() {
            let undone = std::mem::replace(&mut self.present, previous);
            self.future.push(undone);
        }
    }

    pub fn redo(&mut self) {
        self.end_gesture();
        self.merge_key = None;
        if let Some(next) = self.future.pop() {
            let replaced = std::mem::replace(&mut self.present, next);
            self.past.push(replaced);
        }
    }

    /// Goes back to an earlier state, which can be redone step by step.
    /// Returns `false` if it is not in the past.
    pub fn undo_to(&mut self, target: &Arc<Document>) -> bool {
        self.end_gesture();
        let place = self.past.iter().rposition(|step| Arc::ptr_eq(step, target));
        let Some(place) = place else {
            return false;
        };
        while self.past.len() > place {
            self.undo();
        }
        true
    }

    fn push(&mut self, previous: Arc<Document>) {
        self.past.push(previous);
        self.future.clear();
    }
}

fn changed(document: &Arc<Document>, change: impl FnOnce(&mut Document)) -> Arc<Document> {
    let mut next = Document::clone(document);
    change(&mut next);
    Arc::new(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixtures;

    fn renamed(name: &str) -> impl FnOnce(&mut Document) {
        let name = name.to_owned();
        move |document| document.name = name
    }

    #[test]
    fn undo_and_redo_walk_through_every_step() {
        let mut history = History::new(Document::new("0"));
        for step in 1..=500 {
            history.edit(renamed(&step.to_string()));
        }
        for step in (0..500).rev() {
            history.undo();
            assert_eq!(history.present().name, step.to_string());
        }
        assert!(!history.can_undo());
        history.undo();
        assert_eq!(history.present().name, "0");
        while history.can_redo() {
            history.redo();
        }
        assert_eq!(history.present().name, "500");
    }

    #[test]
    fn new_edit_clears_redo_and_unchanged_edit_adds_nothing() {
        let mut history = History::new(Document::new("a"));
        history.edit(renamed("a"));
        assert!(!history.can_undo());
        history.edit(renamed("b"));
        history.undo();
        history.edit(renamed("c"));
        assert!(!history.can_redo());
    }

    #[test]
    fn several_steps_are_undone_at_once() {
        let mut history = History::new(Document::new("a"));
        history.edit(renamed("b"));
        let target = Arc::clone(history.present());
        history.edit(renamed("c"));
        history.edit(renamed("d"));
        assert!(history.undo_to(&target));
        assert_eq!(history.present().name, "b");
        assert!(!history.undo_to(&target), "it is the present now");
        history.redo();
        assert_eq!(history.present().name, "c");
    }

    #[test]
    fn merged_edits_are_one_step() {
        let mut history = History::new(Document::new("a"));
        for name in ["b", "c", "d"] {
            history.edit_merged(1, renamed(name));
        }
        history.edit_merged(2, renamed("e"));
        history.stop_merging();
        history.edit_merged(2, renamed("f"));
        for expected in ["e", "d", "a"] {
            history.undo();
            assert_eq!(history.present().name, expected);
        }
    }

    #[test]
    fn gesture_starts_from_its_base_and_can_be_cancelled() {
        let mut history = History::new(Document::new("a"));
        for _ in 0..3 {
            history.update_gesture(|d| d.name.push('x'));
        }
        history.end_gesture();
        assert_eq!(history.present().name, "ax");
        history.update_gesture(renamed("z"));
        history.cancel_gesture();
        assert_eq!(history.present().name, "ax");
        history.undo();
        assert_eq!(history.present().name, "a");
        assert!(!history.can_undo());
    }

    #[test]
    fn steps_share_unchanged_artboards() {
        let mut history = History::new(fixtures::every_kind());
        let before = Arc::clone(&history.present().artboards[0]);
        history.edit(renamed("renamed"));
        assert!(Arc::ptr_eq(&before, &history.present().artboards[0]));
    }
}
