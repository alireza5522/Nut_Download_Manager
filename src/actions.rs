use super::*;
#[cfg(windows)]
include!("windows_actions.rs");
#[cfg(unix)]
pub use crate::unix::{open, type_name};
pub fn category(m: &mut Manager, q: &Value) -> Result<()> {
    let key = q["id"].as_str().context("Category")?;
    ensure!(
        (key.starts_with('@') && key.len() <= 160 && !key.contains(':'))
            || matches!(
                key,
                "archive" | "document" | "music" | "program" | "video" | "image" | "other"
            ),
        "Invalid category"
    );
    ensure!(
        Path::new(q["folder"].as_str().unwrap_or_default()).is_absolute(),
        "Choose an absolute folder"
    );
    let d = &mut m.data.settings.display;
    d["paths"][key] = q["folder"].clone();
    d["rules"][key] = q["rule"].clone();
    m.save()
}
