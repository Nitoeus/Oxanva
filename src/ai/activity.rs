//! Which AI programs are connected to the open project, and what they did.
//!
//! An entry in the settings of a program only says that it could connect. Here
//! counts what really arrives.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How often a connected program says that it is still there.
pub const HEARTBEAT: Duration = Duration::from_secs(4);
/// A program that was silent for this long has ended.
const PRESENCE: Duration = Duration::from_secs(12);
/// What the connection test calls itself. It is not shown as a program.
pub const CHECK: &str = "oxanva-check";
const LONGEST_NAME: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Running,
    Done,
    Failed,
}

/// Something that a program did in the project.
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    /// Name of the program, as it calls itself. Can be empty.
    pub client: String,
    pub tool: String,
    pub at: Instant,
    pub outcome: Outcome,
}

#[derive(Default)]
struct Log {
    is_open: bool,
    /// Programs and when they were last heard of, in the order they came.
    clients: Vec<(String, Instant)>,
    last: Option<Action>,
}

type Wake = Arc<dyn Fn() + Send + Sync>;

/// Shared by the window and the connection. `wake` tells the window about news.
#[derive(Clone)]
pub struct Activity {
    log: Arc<Mutex<Log>>,
    wake: Wake,
}

/// Names come from other programs, so they are kept short and on one line.
fn clean(name: &str) -> String {
    let letters = name.chars().filter(|letter| !letter.is_control());
    let name: String = letters.take(LONGEST_NAME).collect();
    name.trim().to_owned()
}

impl Activity {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            log: Arc::default(),
            wake: Arc::new(wake),
        }
    }

    fn log(&self) -> MutexGuard<'_, Log> {
        // Every change is complete in itself, so a panic leaves nothing broken.
        self.log
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Whether programs can reach the project. Closing it ends all connections.
    pub fn set_open(&self, is_open: bool) {
        let mut log = self.log();
        log.is_open = is_open;
        log.clients.clear();
    }

    pub fn is_open(&self) -> bool {
        self.log().is_open
    }

    /// A program is there.
    pub fn hello(&self, client: &str) {
        self.hello_at(client, Instant::now());
    }

    fn hello_at(&self, client: &str, now: Instant) {
        let client = clean(client);
        let mut log = self.log();
        log.clients
            .retain(|(_, seen)| now.saturating_duration_since(*seen) < PRESENCE);
        let known = log.clients.iter_mut().find(|(name, _)| *name == client);
        let is_new = known.is_none();
        match known {
            Some((_, seen)) => *seen = now,
            None => log.clients.push((client, now)),
        }
        drop(log);
        if is_new {
            (self.wake)();
        }
    }

    /// A program starts or ends a step.
    pub fn step(&self, client: &str, tool: &str, outcome: Outcome) {
        self.hello(client);
        if client == CHECK {
            return;
        }
        self.log().last = Some(Action {
            client: clean(client),
            tool: tool.to_owned(),
            at: Instant::now(),
            outcome,
        });
        (self.wake)();
    }

    /// Whether this program was heard of recently.
    pub fn knows(&self, client: &str) -> bool {
        self.log().clients.iter().any(|(name, _)| name == client)
    }

    /// Programs that are connected now.
    pub fn active(&self) -> Vec<String> {
        self.active_at(Instant::now())
    }

    fn active_at(&self, now: Instant) -> Vec<String> {
        let log = self.log();
        let present = log.clients.iter().filter(|(name, seen)| {
            name != CHECK && now.saturating_duration_since(*seen) < PRESENCE
        });
        present.map(|(name, _)| name.clone()).collect()
    }

    pub fn last(&self) -> Option<Action> {
        self.log().last.clone()
    }

    /// When to look again, because a program may have ended by then.
    pub fn next_look(&self) -> Option<Duration> {
        let log = self.log();
        let ages = log.clients.iter().map(|(_, seen)| seen.elapsed());
        ages.filter(|age| *age < PRESENCE)
            .map(|age| PRESENCE - age + Duration::from_millis(100))
            .min()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn programs_come_and_go() {
        let news = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&news);
        let activity = Activity::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
        });
        let start = Instant::now();
        activity.hello_at("cursor", start);
        activity.hello_at("cursor", start + HEARTBEAT);
        assert_eq!(news.load(Ordering::Relaxed), 1, "only news wake the window");
        assert_eq!(activity.active_at(start + PRESENCE), ["cursor"]);
        assert!(activity.active_at(start + HEARTBEAT + PRESENCE).is_empty());

        activity.set_open(true);
        assert!(activity.is_open() && activity.active_at(start).is_empty());
    }

    #[test]
    fn steps_are_remembered_but_not_those_of_the_test() {
        let activity = Activity::new(|| {});
        activity.step(CHECK, "get_document", Outcome::Done);
        assert!(activity.knows(CHECK) && activity.last().is_none());
        assert!(activity.active().is_empty());

        activity.step("a\nb", "add_nodes", Outcome::Failed);
        let last = activity.last().unwrap();
        assert_eq!(
            (last.client.as_str(), last.outcome),
            ("ab", Outcome::Failed)
        );
        assert_eq!(activity.active(), ["ab"]);
        assert!(activity.next_look().unwrap() > HEARTBEAT);
    }
}
