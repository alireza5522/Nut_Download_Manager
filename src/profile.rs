use anyhow::{Context, Result, ensure};
use std::path::PathBuf;

pub fn home() -> Result<PathBuf> {
    let p = PathBuf::from(std::env::var_os("HOME").context("Missing home directory")?);
    ensure!(p.is_absolute(), "Invalid home directory");
    Ok(p)
}
pub fn root() -> Result<PathBuf> {
    #[cfg(target_os = "macos")]
    let path = home()?.join("Library/Application Support/Nut");
    #[cfg(target_os = "linux")]
    let path = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or(home()?.join(".local/share"))
        .join("nut");
    Ok(if cfg!(feature = "ui-test") {
        path.join("qa")
    } else {
        path
    })
}
