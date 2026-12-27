//! Finds, downloads and verifies releases on GitHub.
//!
//! The redirect of `releases/latest` is read instead of the GitHub API, whose
//! limit is shared per IP address.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::system::{self, sha256};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const MAX_SUMS: usize = 64 * 1024;
const MAX_SETUP: usize = 200 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32, u32, u32);

impl Version {
    /// Only accepts `1.2.3`; tags of test releases do not count as updates.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.').map(|part| part.parse().ok());
        let version = Self(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(version)
    }

    /// The page of this version, with its notes and files.
    pub fn page(self) -> String {
        format!("{REPOSITORY}/releases/tag/v{self}")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// Why an update did not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Network,
    /// The file is not the one that was published.
    Checksum,
    File,
}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        log::error!("cannot store the update: {error}");
        Self::File
    }
}

/// The latest release, if it is newer than this app.
pub fn newer() -> Result<Option<Version>, Problem> {
    let location = system::redirect(&format!("{REPOSITORY}/releases/latest"))?;
    // Without a release there is simply nothing newer.
    let latest = location.as_deref().and_then(version_in);
    Ok(latest.filter(|version| Some(*version) > Version::parse(CURRENT)))
}

fn version_in(location: &str) -> Option<Version> {
    let (_, tag) = location.split_once("/releases/tag/")?;
    Version::parse(tag.strip_prefix('v')?)
}

/// Downloads the installer and returns its path once its checksum is right.
pub fn download(version: Version, progress: impl FnMut(f32)) -> Result<PathBuf, Problem> {
    let base = format!("{REPOSITORY}/releases/download/v{version}");
    let name = format!("Oxanva-{version}-Setup.exe");
    let sums = system::fetch(&format!("{base}/SHA256SUMS.txt"), MAX_SUMS, |_| {})?;
    let setup = system::fetch(&format!("{base}/{name}"), MAX_SETUP, progress)?;
    verify(&String::from_utf8_lossy(&sums), &name, &setup)?;
    let folder = download_folder();
    fs::create_dir_all(&folder)?;
    let path = folder.join(name);
    fs::write(&path, setup)?;
    Ok(path)
}

/// Compares `data` with the line of `name` in `SHA256SUMS.txt`.
fn verify(sums: &str, name: &str, data: &[u8]) -> Result<(), Problem> {
    let mut lines = sums.lines().filter_map(|line| line.trim().split_once("  "));
    let expected = lines.find(|(_, file)| *file == name);
    let (expected, _) = expected.ok_or(Problem::Checksum)?;
    let actual = sha256(data).ok_or(Problem::Checksum)?;
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(Problem::Checksum)
    }
}

fn download_folder() -> PathBuf {
    std::env::temp_dir().join("Oxanva-Update")
}

/// Removes the installer of an earlier update.
pub fn clean_up() {
    match fs::remove_dir_all(download_folder()) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            log::warn!("cannot remove the old installer: {error}");
        }
        _ => {}
    }
}

/// The uninstaller is only there after a real installation. Others get the
/// download page.
pub fn can_install() -> bool {
    std::env::current_exe().is_ok_and(|exe| exe.with_file_name("unins000.exe").exists())
}

pub fn install(setup: &Path) -> io::Result<()> {
    let mut command = Command::new(setup);
    command.args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]);
    command.spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        let version = |text| Version::parse(text).unwrap();
        assert!(version("1.10.0") > version("1.9.9"));
        assert_eq!(version("1.2.3").to_string(), "1.2.3");
        for odd in ["", "1.2", "1.2.3.4", "1.2.3-beta", "../1.2.3"] {
            assert_eq!(Version::parse(odd), None, "{odd}");
        }
        assert!(Version::parse(CURRENT).is_some());
    }

    #[test]
    fn reads_the_version_from_the_redirect() {
        let page = Version::parse("1.2.0").unwrap().page();
        assert_eq!(version_in(&page), Version::parse("1.2.0"));
        // Without a release GitHub redirects to the list.
        assert_eq!(version_in(&format!("{REPOSITORY}/releases")), None);
    }

    #[cfg(windows)]
    #[test]
    fn only_the_right_file_passes() {
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let sums = format!("{hash}  a.exe\r\n{hash}  b.zip\r\n");
        assert_eq!(verify(&sums, "a.exe", b"abc"), Ok(()));
        assert_eq!(verify(&sums, "a.exe", b"abd"), Err(Problem::Checksum));
        assert_eq!(verify(&sums, "c.exe", b"abc"), Err(Problem::Checksum));
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "needs an internet connection"]
    fn github_answers() {
        let bat = "https://github.com/sharkdp/bat/releases";
        let location = system::redirect(&format!("{bat}/latest")).unwrap();
        let location = location.expect("there are releases");
        assert!(version_in(&location).is_some(), "{location}");
        // Files of a release are on another host as well.
        let file = "https://github.com/sharkdp/bat/raw/v0.24.0/LICENSE-MIT";
        let data = system::fetch(file, MAX_SUMS, |_| {}).unwrap();
        assert!(String::from_utf8_lossy(&data).contains("MIT"));
        let too_large = system::fetch(file, 100, |_| {});
        assert_eq!(too_large, Err(Problem::Network));
        let missing = system::redirect("https://github.com/sharkdp/none/releases/latest");
        assert_eq!(missing, Ok(None));
    }
}
