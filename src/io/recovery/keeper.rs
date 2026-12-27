//! Keeps the safety copy of the open project up to date.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::Slot;
use crate::io::project;
use crate::model::Document;

/// The longest time that work stays without a copy.
const DELAY: Duration = Duration::from_secs(10);

enum Job {
    Write {
        slot: Arc<Slot>,
        document: Arc<Document>,
        original: Option<PathBuf>,
    },
    Clear(Arc<Slot>),
}

pub struct Keeper {
    folder: PathBuf,
    /// Made when there is something to write for the first time.
    slot: Option<Arc<Slot>>,
    has_copy: bool,
    /// The last document that needs no more work.
    handled: Option<Arc<Document>>,
    /// When the changes since then get written.
    due: Option<Instant>,
    is_writing: bool,
    /// `None` only while dropping.
    jobs: Option<Sender<Job>>,
    results: Receiver<io::Result<()>>,
    writer: Option<JoinHandle<()>>,
}

/// What came out of a look at the open project.
#[derive(Default)]
pub struct Outcome {
    /// When to look again.
    pub wait: Option<Duration>,
    pub error: Option<io::Error>,
}

impl Keeper {
    /// `document` counts as saved.
    pub fn new(folder: PathBuf, document: Arc<Document>) -> io::Result<Self> {
        let (jobs, incoming) = channel();
        let (report, results) = channel();
        // Projects can be large, so the window does not wait for the disk.
        let writer = thread::Builder::new()
            .name("safety copy".to_owned())
            .spawn(move || write_all(&incoming, &report))?;
        Ok(Self {
            folder,
            slot: None,
            has_copy: false,
            handled: Some(document),
            due: None,
            is_writing: false,
            jobs: Some(jobs),
            results,
            writer: Some(writer),
        })
    }

    /// Writes changed work once its time has come.
    pub fn update(
        &mut self,
        now: Instant,
        document: &Arc<Document>,
        original: Option<&Path>,
        is_dirty: impl FnOnce() -> bool,
    ) -> Outcome {
        let mut outcome = Outcome::default();
        for result in self.results.try_iter() {
            self.is_writing = false;
            if let Err(error) = result {
                // Try again later.
                self.handled = None;
                outcome.error = Some(error);
            }
        }
        let handled = self.handled.as_ref();
        if handled.is_some_and(|handled| Arc::ptr_eq(handled, document)) {
            self.due = None;
            // Problems with the last copy should be noticed too.
            outcome.wait = self.is_writing.then_some(Duration::from_secs(1));
            return outcome;
        }
        let due = *self.due.get_or_insert(now + DELAY);
        if now < due || self.is_writing {
            let wait = due.saturating_duration_since(now);
            outcome.wait = Some(wait.max(Duration::from_millis(100)));
            return outcome;
        }
        if !is_dirty() {
            self.settle(document);
            return outcome;
        }
        self.due = None;
        outcome.wait = Some(Duration::from_secs(1));
        match self.slot() {
            Ok(slot) => {
                self.handled = Some(Arc::clone(document));
                self.has_copy = true;
                self.is_writing = true;
                self.send(Job::Write {
                    slot,
                    document: Arc::clone(document),
                    original: original.map(Path::to_owned),
                });
            }
            Err(error) => outcome.error = Some(error),
        }
        outcome
    }

    /// Drops the copy, because `document` is saved or its changes are not
    /// wanted.
    pub fn settle(&mut self, document: &Arc<Document>) {
        self.handled = Some(Arc::clone(document));
        self.due = None;
        if std::mem::take(&mut self.has_copy)
            && let Some(slot) = self.slot.clone()
        {
            self.send(Job::Clear(slot));
        }
    }

    /// Goes on with the copy that another app has left behind.
    pub fn adopt(&mut self, slot: Slot) {
        if let Some(handled) = self.handled.take() {
            self.settle(&handled);
        }
        self.handled = None;
        self.slot = Some(Arc::new(slot));
        self.has_copy = true;
    }

    fn slot(&mut self) -> io::Result<Arc<Slot>> {
        if let Some(slot) = &self.slot {
            return Ok(Arc::clone(slot));
        }
        let slot = Arc::new(Slot::new(&self.folder)?);
        self.slot = Some(Arc::clone(&slot));
        Ok(slot)
    }

    fn send(&self, job: Job) {
        let sent = self.jobs.as_ref().map(|jobs| jobs.send(job));
        if !matches!(sent, Some(Ok(()))) {
            log::error!("nothing writes safety copies any more");
        }
    }
}

impl Drop for Keeper {
    /// Finishes what was begun, but leaves the copy where it is: only
    /// [`Keeper::settle`] says that nobody needs it.
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(writer) = self.writer.take()
            && writer.join().is_err()
        {
            log::error!("writing safety copies has crashed");
        }
    }
}

fn write_all(jobs: &Receiver<Job>, report: &Sender<io::Result<()>>) {
    for job in jobs {
        match job {
            Job::Write {
                slot,
                document,
                original,
            } => {
                let path = slot.project();
                let result = project::save_copy(&document, &path, original.as_deref());
                if report.send(result).is_err() {
                    // The app is closing, which the last jobs may outlive.
                    log::debug!("nobody waits for the safety copy");
                }
            }
            Job::Clear(slot) => slot.clear(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::leftovers;
    use super::*;
    use crate::io::TestFolder;
    use crate::model::fixtures;

    fn files(folder: &TestFolder) -> usize {
        std::fs::read_dir(&folder.0).unwrap().count()
    }

    #[test]
    fn changes_are_copied_until_they_are_saved() {
        let folder = TestFolder::new("keeper");
        let saved = Arc::new(fixtures::every_kind());
        let changed = Arc::new(fixtures::rectangles(&[[1.0, 2.0]]));
        let start = Instant::now();
        let later = start + DELAY;

        let mut keeper = Keeper::new(folder.0.clone(), Arc::clone(&saved)).unwrap();
        let outcome = keeper.update(start, &saved, None, || panic!("nothing changed"));
        assert_eq!(outcome.wait, None, "an idle app sleeps");
        let outcome = keeper.update(start, &changed, None, || panic!("too early"));
        assert_eq!(outcome.wait, Some(DELAY));
        keeper.update(later, &changed, None, || true);
        // Ends as after a crash, only that the last copy is complete.
        drop(keeper);
        let mut found = leftovers(&folder.0).unwrap();
        let path = found[0].slot.project();
        assert_eq!(project::load(&path).unwrap(), *changed);

        let mut keeper = Keeper::new(folder.0.clone(), Arc::clone(&saved)).unwrap();
        keeper.adopt(found.remove(0).slot);
        keeper.update(start, &saved, None, || true);
        keeper.update(later, &saved, None, || true);
        keeper.settle(&saved);
        drop(keeper);
        assert_eq!(files(&folder), 0);
    }

    #[test]
    fn undone_changes_need_no_copy() {
        let folder = TestFolder::new("keeper-undo");
        let saved = Arc::new(fixtures::every_kind());
        let start = Instant::now();
        let mut keeper = Keeper::new(folder.0.clone(), saved).unwrap();
        let undone = Arc::new(fixtures::every_kind());
        keeper.update(start, &undone, None, || false);
        keeper.update(start + DELAY, &undone, None, || false);
        drop(keeper);
        assert_eq!(files(&folder), 0);
    }

    #[test]
    fn failures_are_reported_and_tried_again() {
        let folder = TestFolder::new("keeper-failure");
        let blocked = folder.0.join("file");
        std::fs::write(&blocked, "").unwrap();
        let start = Instant::now();
        let saved = Arc::new(fixtures::every_kind());
        let mut keeper = Keeper::new(blocked, saved).unwrap();
        let changed = Arc::new(fixtures::rectangles(&[[1.0, 2.0]]));
        keeper.update(start, &changed, None, || true);
        let outcome = keeper.update(start + DELAY, &changed, None, || true);
        assert!(outcome.error.is_some());
        let outcome = keeper.update(start + DELAY, &changed, None, || true);
        assert_eq!(outcome.wait, Some(DELAY));
    }
}
