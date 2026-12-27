//! Keeps track of new versions in the background. Downloads only when asked.

mod release;
mod system;

pub use release::{CURRENT, Problem, REPOSITORY, Version};
pub use system::open_page;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Unknown,
    Checking,
    CheckFailed,
    Latest,
    Available(Version),
    /// The person does not want to hear about it for now.
    Postponed(Version),
    Downloading {
        version: Version,
        /// Share of the file that has arrived, 0.0 to 1.0.
        share: f32,
    },
    /// The verified installer, to be started once the project is safe.
    Ready(Version, PathBuf),
    Failed(Version, Problem),
}

impl State {
    pub fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading { .. } | Self::Ready(..)
        )
    }
}

#[derive(Clone)]
pub struct Updater {
    state: Arc<Mutex<State>>,
    /// Shows the window anew after a change.
    wake: Arc<dyn Fn() + Send + Sync>,
    /// Only an installed copy can replace itself.
    pub can_install: bool,
}

impl Updater {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            state: Arc::default(),
            wake: Arc::new(wake),
            can_install: release::can_install(),
        }
    }

    pub fn state(&self) -> State {
        self.lock().clone()
    }

    pub fn set(&self, state: State) {
        *self.lock() = state;
        (self.wake)();
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Checks now and then once a day.
    pub fn watch(&self) {
        let updater = self.clone();
        self.spawn(move || {
            release::clean_up();
            loop {
                updater.run_check();
                std::thread::sleep(INTERVAL);
            }
        });
    }

    pub fn check(&self) {
        let updater = self.clone();
        self.spawn(move || updater.run_check());
    }

    fn spawn(&self, work: impl FnOnce() + Send + 'static) {
        let builder = std::thread::Builder::new().name("update".to_owned());
        if let Err(error) = builder.spawn(work) {
            log::error!("cannot look for updates: {error}");
            self.set(State::CheckFailed);
        }
    }

    fn run_check(&self) {
        let previous = {
            let mut state = self.lock();
            if state.is_busy() {
                return;
            }
            std::mem::replace(&mut *state, State::Checking)
        };
        (self.wake)();
        self.set(match release::newer() {
            Ok(Some(version)) => State::Available(version),
            Ok(None) => State::Latest,
            Err(problem) => {
                log::warn!("cannot look for updates: {problem:?}");
                match previous {
                    // Being offline does not make a known update disappear.
                    State::Available(_) | State::Postponed(_) => previous,
                    _ => State::CheckFailed,
                }
            }
        });
    }

    pub fn download(&self, version: Version) {
        {
            let mut state = self.lock();
            if state.is_busy() {
                return;
            }
            let share = 0.0;
            *state = State::Downloading { version, share };
        }
        let updater = self.clone();
        self.spawn(move || {
            let mut shown = 0.0;
            let result = release::download(version, |share| {
                // Whole percents are enough and cost fewer frames.
                if share - shown >= 0.01 {
                    shown = share;
                    updater.set(State::Downloading { version, share });
                }
            });
            updater.set(match result {
                Ok(setup) => State::Ready(version, setup),
                Err(problem) => {
                    log::error!("cannot download version {version}: {problem:?}");
                    State::Failed(version, problem)
                }
            });
        });
    }

    /// Starts the installer, which opens the app again when it is done.
    /// Returns whether the app has to close now.
    pub fn install(&self, version: Version, setup: &Path) -> bool {
        match release::install(setup) {
            Ok(()) => true,
            Err(error) => {
                log::error!("cannot start the installer: {error}");
                self.set(State::Failed(version, Problem::File));
                false
            }
        }
    }
}
