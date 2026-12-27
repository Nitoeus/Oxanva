//! Preferences that are kept between sessions, and where app data lives.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::ai::chat::AiSettings;
use crate::canvas::ViewOptions;
use crate::i18n::Language;
use crate::io::write_atomically;
use crate::ui::theme::ThemeChoice;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeChoice,
    pub language: Language,
    pub view: ViewOptions,
    /// Show changes at once instead of animating them.
    pub reduce_motion: bool,
    /// Projects that were used last, the latest first.
    pub recent: Vec<PathBuf>,
    /// Shows the properties on the right.
    pub inspector: bool,
    /// Sections of the side panels that are folded away.
    pub folded: BTreeSet<String>,
    pub ai: AiSettings,
    /// Lets AI programs on this computer edit the open project.
    pub live: bool,
}

/// How many projects are remembered.
const RECENT: usize = 10;

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::default(),
            language: Language::En,
            view: ViewOptions::default(),
            reduce_motion: false,
            recent: Vec::new(),
            inspector: true,
            folded: BTreeSet::new(),
            ai: AiSettings::default(),
            live: true,
        }
    }
}

/// The app's own folder in the user's local data, created when needed.
pub fn data_folder() -> io::Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".local/share")))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no folder for app data"))?;
    let folder = base.join("Oxanva");
    fs::create_dir_all(&folder)?;
    Ok(folder)
}

impl Settings {
    fn path() -> io::Result<PathBuf> {
        Ok(data_folder()?.join("settings.json"))
    }

    /// Loads the settings, or the defaults if there are none yet.
    pub fn load() -> Self {
        let result = Self::path().and_then(|path| Self::read(&path));
        match result {
            Ok(settings) => settings,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(error) => {
                log::warn!("using default settings, cannot read the saved ones: {error}");
                Self::default()
            }
        }
    }

    /// Puts a project at the top of the list.
    pub fn remember(&mut self, path: &Path) {
        // Rare names that are not valid text cannot be written.
        if path.to_str().is_some() {
            self.forget(path);
            self.recent.insert(0, path.to_owned());
            self.recent.truncate(RECENT);
        }
    }

    pub fn forget(&mut self, path: &Path) {
        self.recent.retain(|known| known != path);
    }

    pub fn save(&self) -> io::Result<()> {
        self.write(&Self::path()?)
    }

    fn read(path: &Path) -> io::Result<Self> {
        let mut settings: Self = serde_json::from_slice(&fs::read(path)?)?;
        let size = settings.view.grid_size;
        if !(1.0..=1000.0).contains(&size) {
            settings.view.grid_size = ViewOptions::default().grid_size;
        }
        Ok(settings)
    }

    fn write(&self, path: &Path) -> io::Result<()> {
        write_atomically(path, |writer| {
            serde_json::to_writer_pretty(writer, self).map_err(io::Error::from)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::TestFolder;

    #[test]
    fn projects_are_listed_once() {
        let mut settings = Settings::default();
        for index in 0..RECENT + 3 {
            settings.remember(Path::new(&format!("{index}.rxd")));
        }
        assert_eq!(settings.recent.len(), RECENT);
        settings.remember(Path::new("5.rxd"));
        assert_eq!(settings.recent.len(), RECENT);
        assert_eq!(settings.recent[..2], ["5.rxd", "12.rxd"].map(PathBuf::from));
        settings.forget(Path::new("5.rxd"));
        assert_eq!(settings.recent[0], Path::new("12.rxd"));
    }

    #[test]
    fn settings_survive_a_restart_and_odd_files() {
        let folder = TestFolder::new("settings");
        let path = folder.0.join("settings.json");
        let settings = Settings {
            theme: ThemeChoice::Light,
            language: Language::Tr,
            view: ViewOptions {
                grid: true,
                ..ViewOptions::default()
            },
            reduce_motion: true,
            recent: vec![PathBuf::from("C:/work/Çalışma.rxd")],
            inspector: false,
            folded: BTreeSet::from(["fill".to_owned()]),
            ai: AiSettings {
                provider: "ollama".to_owned(),
                ..AiSettings::default()
            },
            live: false,
        };
        settings.write(&path).unwrap();
        assert_eq!(Settings::read(&path).unwrap(), settings);
        fs::write(&path, r#"{"theme":"light","view":{"grid_size":0}}"#).unwrap();
        let loaded = Settings::read(&path).unwrap();
        assert_eq!(loaded.theme, ThemeChoice::Light);
        assert_eq!(loaded.view, ViewOptions::default());
        fs::write(&path, "broken").unwrap();
        assert!(Settings::read(&path).is_err());
    }
}
