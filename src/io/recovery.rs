//! Safety copies of unsaved work, so that a crash loses little.
//!
//! Every running app writes to a copy of its own, next to a file that it
//! keeps locked. The lock ends with the app, however it ends, so a copy that
//! nobody holds was left behind.

mod keeper;

pub use keeper::Keeper;

use std::collections::BTreeSet;
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::project::{self, EXTENSION};

const LOCK: &str = "lock";

/// The place of one copy. Nobody else uses it while this exists.
pub struct Slot {
    folder: PathBuf,
    name: String,
    /// Closing the file ends the lock.
    _lock: File,
}

impl Slot {
    fn new(folder: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let time = SystemTime::now().duration_since(UNIX_EPOCH);
        let time = time.map_err(io::Error::other)?.as_nanos();
        let name = format!("{time}-{}", std::process::id());
        let slot = Self::claim(folder, name)?;
        slot.ok_or_else(|| io::Error::new(io::ErrorKind::ResourceBusy, "the name is taken"))
    }

    /// Returns `None` while another app uses the place.
    fn claim(folder: &Path, name: String) -> io::Result<Option<Self>> {
        let path = folder.join(format!("{name}.{LOCK}"));
        let mut options = File::options();
        let lock = options
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(Self {
                folder: folder.to_owned(),
                name,
                _lock: lock,
            })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }

    /// The copy, which is a normal project file.
    pub fn project(&self) -> PathBuf {
        self.folder.join(format!("{}.{EXTENSION}", self.name))
    }

    /// Removes the copy.
    pub fn clear(&self) {
        remove(&self.project());
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        if !self.project().exists() {
            remove(&self.folder.join(format!("{}.{LOCK}", self.name)));
        }
    }
}

fn remove(path: &Path) {
    if let Err(error) = fs::remove_file(path)
        && error.kind() != io::ErrorKind::NotFound
    {
        log::warn!("cannot remove {}: {error}", path.display());
    }
}

/// Unsaved work of an app that ended without closing its project.
pub struct Leftover {
    pub slot: Slot,
    /// The project file that the work belongs to, if it had one.
    pub original: Option<PathBuf>,
    pub time: SystemTime,
}

/// Finds unsaved work, the latest first.
pub fn leftovers(folder: &Path) -> io::Result<Vec<Leftover>> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut files = Vec::new();
    for entry in entries {
        files.push(entry?.file_name().to_string_lossy().into_owned());
    }
    let names: BTreeSet<&str> = files.iter().filter_map(|f| f.split('.').next()).collect();
    let mut found = Vec::new();
    for name in names {
        let slot = match Slot::claim(folder, name.to_owned()) {
            Ok(Some(slot)) => slot,
            Ok(None) => continue,
            Err(error) => {
                log::warn!("cannot check the safety copy {name}: {error}");
                continue;
            }
        };
        // Left by a crash in the middle of writing.
        let begun = files.iter().filter(|file| file.ends_with(".tmp"));
        for file in begun.filter(|file| file.split('.').next() == Some(name)) {
            remove(&folder.join(file));
        }
        let path = slot.project();
        if let Ok(time) = fs::metadata(&path).and_then(|data| data.modified()) {
            found.push(Leftover {
                original: project::original(&path),
                slot,
                time,
            });
        }
    }
    found.sort_by_key(|leftover| std::cmp::Reverse(leftover.time));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::TestFolder;
    use crate::model::fixtures;

    #[test]
    fn only_abandoned_copies_are_found() {
        let folder = TestFolder::new("leftovers");
        assert!(leftovers(&folder.0.join("missing")).unwrap().is_empty());

        let slot = Slot::new(&folder.0).unwrap();
        let document = fixtures::every_kind();
        let original = Path::new("C:/work/Ünal.rxd");
        project::save_copy(&document, &slot.project(), Some(original)).unwrap();
        let begun = folder.0.join(format!("{}.rxd.1.tmp", slot.name));
        fs::write(&begun, "{").unwrap();
        assert!(leftovers(&folder.0).unwrap().is_empty(), "still in use");

        drop(slot);
        let found = leftovers(&folder.0).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].original.as_deref(), Some(original));
        assert_eq!(project::load(&found[0].slot.project()).unwrap(), document);
        assert!(!begun.exists());
        assert!(leftovers(&folder.0).unwrap().is_empty(), "offered once");

        found[0].slot.clear();
        drop(found);
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 0);
    }
}
