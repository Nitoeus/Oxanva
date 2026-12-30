//! The file that leads programs to an open window.

use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::ai::write_file;

/// How often a window looks whether another one left it behind.
pub(super) const WATCH: Duration = Duration::from_secs(3);

#[derive(Serialize, Deserialize)]
pub(super) struct Endpoint {
    pub port: u16,
    pub token: String,
}

pub(super) fn read_endpoint(file: &Path) -> Option<Endpoint> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

/// 128 random bits; the standard library seeds its hashers from the operating system.
fn random_token() -> String {
    let part = || {
        std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish()
    };
    format!("{:016x}{:016x}", part(), part())
}

/// What one window writes. The window that wrote last gets the programs.
pub(super) struct Entry {
    file: PathBuf,
    token: String,
    endpoint: Vec<u8>,
    is_closed: Mutex<bool>,
    closing: Condvar,
}

impl Entry {
    /// Leads all programs to the window that listens on `port`.
    pub fn write(file: PathBuf, port: u16) -> Result<Self, String> {
        let token = random_token();
        let endpoint = Endpoint {
            port,
            token: token.clone(),
        };
        let entry = Self {
            file,
            token,
            endpoint: serde_json::to_vec(&endpoint).map_err(|e| e.to_string())?,
            is_closed: Mutex::new(false),
            closing: Condvar::new(),
        };
        entry.claim()?;
        Ok(entry)
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn claim(&self) -> Result<(), String> {
        write_file(&self.file, &self.endpoint)
    }

    pub fn is_current(&self) -> bool {
        read_endpoint(&self.file).is_some_and(|e| e.token == self.token)
    }

    fn state(&self) -> MutexGuard<'_, bool> {
        self.is_closed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_closed(&self) -> bool {
        *self.state()
    }

    pub fn close(&self) {
        *self.state() = true;
        self.closing.notify_all();
    }

    /// Another window may have replaced the file in the meantime.
    pub fn remove(&self) {
        if self.is_current()
            && let Err(e) = std::fs::remove_file(&self.file)
        {
            log::warn!("live connection: {e}");
        }
    }

    /// Writes the file again if it is gone, because the window that wrote it
    /// last was closed. Ends when this window closes.
    pub fn watch(&self) {
        let mut is_closed = self.state();
        while !*is_closed {
            if !self.file.exists()
                && let Err(e) = self.claim()
            {
                log::warn!("live connection: {e}");
            }
            (is_closed, _) = self
                .closing
                .wait_timeout(is_closed, WATCH)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}
