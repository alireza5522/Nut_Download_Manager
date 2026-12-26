use super::*;
pub fn resource(name: &str) -> Result<std::path::PathBuf> {
    let path = std::env::current_exe()?;
    #[cfg(target_os = "macos")]
    if let Some(dir) = path.parent().filter(|dir| dir.ends_with("Contents/MacOS")) {
        return Ok(dir.with_file_name("Resources").join(name));
    }
    Ok(path.with_file_name(name))
}
fn config() -> Result<Value> {
    let path = resource("support.json")?;
    let src = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            include_str!("../support.json").to_owned()
        }
        Err(e) => return Err(e.into()),
    };
    let cfg: Value =
        serde_json::from_str(src.trim_start_matches('\u{feff}')).context("Invalid support.json")?;
    ensure!(
        cfg["donations"].is_array(),
        "Missing donations array in support.json"
    );
    Ok(cfg)
}
pub fn has_repository() -> bool {
    config().and_then(|cfg| target(&cfg, "home")).is_ok()
}
pub fn donations() -> Result<Value> {
    Ok(config()?["donations"].clone())
}
fn target(cfg: &Value, op: &str) -> Result<String> {
    let base = cfg["github"]
        .as_str()
        .context("Missing github in support.json")?
        .trim_end_matches('/');
    let path = base
        .strip_prefix("https://github.com/")
        .context("Expected GitHub repository URL")?;
    ensure!(
        path.split('/').count() == 2
            && path.split('/').all(|p| !matches!(p, "" | "." | "..")
                && p.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))),
        "Invalid GitHub repository"
    );
    Ok(match op {
        "home" => base.to_string(),
        "support" => format!("{base}/issues"),
        "updates" => format!("{base}/releases/latest"),
        "tell" => format!("mailto:?subject=Nut%20Download%20Manager&body=Download%20from%20{base}"),
        _ => anyhow::bail!("Unknown destination"),
    })
}
#[cfg(unix)]
pub fn open(_: WindowId, op: &str) -> Result<()> {
    unix::open_uri(&target(&config()?, op)?)
}
#[cfg(windows)]
pub fn open(h: HWND, op: &str) -> Result<()> {
    let link = target(&config()?, op)?;
    let result = unsafe {
        ShellExecuteW(
            Some(h),
            w!("open"),
            &HSTRING::from(link),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    ensure!(
        result.0 as isize > 32,
        "Windows could not open this link. Check your default browser or mail app."
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_destinations_and_mail_draft() {
        let cfg = json!({"github":"https://github.com/example/nut/"});
        assert_eq!(
            target(&cfg, "updates").unwrap(),
            "https://github.com/example/nut/releases/latest"
        );
        assert!(
            target(&cfg, "tell")
                .unwrap()
                .starts_with("mailto:?subject=Nut%20")
        );
        assert!(target(&cfg, "support").unwrap().ends_with("/issues"));
        assert!(target(&json!({"github":""}), "home").is_err());
        assert!(target(&json!({"github":"https://example.org"}), "tell").is_err());
    }
}
