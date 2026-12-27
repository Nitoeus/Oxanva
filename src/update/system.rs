//! What the system does for updates: requests over HTTPS, checksums and opening
//! pages. Requests carry no name of the app or the person and no cookies.

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::{fetch, open_page, redirect, sha256};

#[cfg(not(windows))]
pub use none::{fetch, open_page, redirect, sha256};

#[cfg(not(windows))]
mod none {
    //! There are no installers for other systems.

    use crate::update::Problem;

    pub fn redirect(_: &str) -> Result<Option<String>, Problem> {
        Ok(None)
    }

    pub fn fetch(_: &str, _: usize, _: impl FnMut(f32)) -> Result<Vec<u8>, Problem> {
        Err(Problem::Network)
    }

    pub fn sha256(_: &[u8]) -> Option<String> {
        None
    }

    pub fn open_page(url: &str) {
        if let Err(error) = std::process::Command::new("xdg-open").arg(url).spawn() {
            log::error!("cannot open {url}: {error}");
        }
    }
}
