//! AI access to the open project. Every tool changes it through the editor, so
//! each AI edit can be inspected, changed and undone by hand.

pub mod activity;
pub mod chat;
pub mod check;
pub mod connect;
pub mod live;
pub mod mcp;
pub mod tools;

use std::path::{Path, PathBuf};

use crate::io::write_atomically;
use crate::settings;

/// A file in the app's own folder.
fn data_file(name: &str) -> Result<PathBuf, String> {
    let folder = settings::data_folder();
    folder
        .map(|folder| folder.join(name))
        .map_err(|error| format!("no folder for app data: {error}"))
}

fn write_file(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| format!("could not write {}: {error}", path.display()))?;
    }
    write_atomically(path, |writer| writer.write_all(data))
        .map_err(|error| format!("could not write {}: {error}", path.display()))
}

#[cfg(test)]
mod tests;
