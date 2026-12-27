//! Gives the Windows program its icon, version details and manifest, with the
//! resource compiler of the Windows SDK.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, io};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    let target = |name: &str| env::var(name).unwrap_or_default();
    if target("CARGO_CFG_TARGET_OS") != "windows" || target("CARGO_CFG_TARGET_ENV") != "msvc" {
        return;
    }
    match compile() {
        Ok(file) => println!("cargo:rustc-link-arg-bins={}", file.display()),
        // The app works without them, so this must not stop the build.
        Err(error) => println!("cargo:warning=the program has no icon: {error}"),
    }
}

fn compile() -> io::Result<PathBuf> {
    let folder = PathBuf::from(env::var("OUT_DIR").map_err(io::Error::other)?);
    let assets = env::var("CARGO_MANIFEST_DIR").map_err(io::Error::other)?;
    let assets = Path::new(&assets).join("assets");
    let version = env::var("CARGO_PKG_VERSION").map_err(io::Error::other)?;
    let script = folder.join("oxanva.rc");
    let result = folder.join("oxanva.res");
    fs::write(&script, resources(&assets, &version))?;
    let status = Command::new(compiler()?)
        .args(["/nologo", "/fo"])
        .args([&result, &script])
        .status()?;
    if status.success() {
        Ok(result)
    } else {
        Err(io::Error::other(format!("rc.exe ended with {status}")))
    }
}

/// The newest `rc.exe`, which comes with the Build Tools that Rust needs.
fn compiler() -> io::Result<PathBuf> {
    let programs = env::var("ProgramFiles(x86)").map_err(io::Error::other)?;
    let kits = Path::new(&programs).join(r"Windows Kits\10\bin");
    let mut found = Vec::new();
    for entry in fs::read_dir(kits)? {
        let path = entry?.path().join(r"x64\rc.exe");
        if path.exists() {
            found.push(path);
        }
    }
    found.sort();
    let newest = found.pop();
    newest.ok_or_else(|| io::Error::other("there is no rc.exe in the Windows SDK"))
}

fn resources(assets: &Path, version: &str) -> String {
    let file = |name: &str| assets.join(name).display().to_string().replace('\\', "/");
    let icon = file("icon.ico");
    let manifest = file("app.manifest");
    let numbers = version.replace('.', ",");
    format!(
        r#"1 ICON "{icon}"
1 24 "{manifest}"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Nitoeus"
      VALUE "FileDescription", "Oxanva"
      VALUE "ProductName", "Oxanva"
      VALUE "OriginalFilename", "Oxanva.exe"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
      VALUE "LegalCopyright", "GPL-3.0-or-later"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    )
}
