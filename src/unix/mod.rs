//! Native shells own all widgets. Rust owns the library, queues and IPC.
use super::*;
use std::ffi::{CStr, CString, c_char, c_int};
use std::process::{Command, Stdio};
mod desktop;
mod system;
pub use desktop::{Screen, run};
pub use system::*;

pub type WindowId = u32;
unsafe extern "C" {
    fn nut_dialog(id: WindowId, kind: *const c_char, value: *const c_char) -> *mut c_char;
    #[cfg(not(test))]
    fn nut_secret(key: *const c_char, value: *const c_char) -> *mut c_char;
}
fn owned(ptr: *mut c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    // Native shims only return malloc-owned UTF-8 strings.
    unsafe {
        let text = CStr::from_ptr(ptr).to_string_lossy().into_owned();
        libc::free(ptr.cast());
        Some(text)
    }
}
fn dialog(id: WindowId, kind: &str, text: &str) -> Option<String> {
    let kind = CString::new(kind).ok()?;
    let text = CString::new(text).ok()?;
    owned(unsafe { nut_dialog(id, kind.as_ptr(), text.as_ptr()) })
}
pub fn alert(message: &str) {
    #[cfg(feature = "ui-test")]
    if std::env::var_os("NUT_SMOKE").is_some() {
        eprintln!("WebKit test alert: {message}");
        std::process::exit(1);
    }
    dialog(1, "alert", message);
}
pub fn confirm(message: &str) -> bool {
    dialog(1, "confirm", message).is_some()
}
pub fn pick(h: WindowId, kind: &str, value: &str) -> Result<Option<String>> {
    ensure!(
        matches!(kind, "folder" | "save" | "any" | "wav" | "exe"),
        "Invalid file dialog"
    );
    let path = dialog(h, kind, value);
    if let Some(p) = &path {
        ensure!(Path::new(p).is_absolute(), "Choose an absolute path")
    }
    Ok(path)
}
pub fn pick_option(h: WindowId, q: &Value) -> Result<Option<String>> {
    pick(
        h,
        q["kind"].as_str().unwrap_or_default(),
        q["initial"].as_str().unwrap_or_default(),
    )
}
pub fn choose_folder(h: WindowId, initial: &str) -> Result<Option<String>> {
    pick(h, "folder", initial)
}
pub fn choose_font(m: &mut Manager, h: WindowId) -> Result<()> {
    if let Some(font) = dialog(h, "font", "") {
        let (size, family) = font.split_once('\n').context("Invalid font")?;
        let mut settings = m.data.settings.clone();
        settings.display["font"] = json!(size.parse::<u32>()?.clamp(8, 64));
        settings.display["fontFamily"] = json!(family);
        m.settings(settings)?;
    }
    Ok(())
}
pub fn copy_url(h: WindowId, text: &str) -> Result<()> {
    dialog(h, "copy", text).context("Cannot write clipboard")?;
    Ok(())
}
pub fn read_links(h: WindowId) -> Result<String> {
    Ok(clipboard_links(&dialog(h, "paste", "").unwrap_or_default()))
}
pub fn import_links(h: WindowId, ef2: bool) -> Result<(String, Value)> {
    let Some(path) = pick(h, "any", "")? else {
        return Ok((String::new(), json!({})));
    };
    ensure!(fs::metadata(&path)?.len() < 8_500_000, "File too large");
    let text = fs::read_to_string(path)?;
    Ok((
        import_text(&text, ef2)?,
        if ef2 { ef2_referers(&text) } else { json!({}) },
    ))
}
pub fn export_list(h: WindowId, text: &str, ef2: bool) -> Result<bool> {
    let Some(path) = pick(h, "save", if ef2 { "Nut.ef2" } else { "Nut.txt" })? else {
        return Ok(false);
    };
    fs::write(path, text)?;
    Ok(true)
}
pub fn toolbar_folder() -> Result<PathBuf> {
    let dir = profile::root()?.join("Toolbars");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}
fn launch(command: &mut Command) -> Result<()> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
pub fn open_uri(text: &str) -> Result<()> {
    ensure!(
        text.starts_with("https://github.com/")
            || text.starts_with("mailto:")
            || Path::new(text).is_absolute(),
        "Unsupported destination"
    );
    launch(
        Command::new(if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "xdg-open"
        })
        .arg(text),
    )
}
pub fn reveal(path: &Path, select: bool) -> Result<()> {
    ensure!(path.is_absolute(), "Expected absolute path");
    if select && cfg!(target_os = "macos") {
        return launch(Command::new("/usr/bin/open").arg("-R").arg(path));
    }
    let dir = if select {
        path.parent().context("Missing directory")?
    } else {
        path
    };
    open_uri(dir.to_str().context("Invalid path")?)
}
pub fn open(h: WindowId, path: &Path, choose: bool) -> Result<()> {
    ensure!(path.is_absolute() && path.is_file(), "File not found");
    if choose {
        let result = dialog(h, "openWith", path.to_str().context("Invalid path")?);
        #[cfg(target_os = "linux")]
        if let Some(error) = result.filter(|s| !s.is_empty()) {
            anyhow::bail!("{error}");
        }
        #[cfg(target_os = "macos")]
        if let Some(app) = result {
            ensure!(
                Path::new(&app).is_absolute() && app.ends_with(".app"),
                "Choose an application"
            );
            launch(Command::new("/usr/bin/open").arg("-a").arg(app).arg(path))?;
        }
        Ok(())
    } else {
        open_uri(path.to_str().context("Invalid path")?)
    }
}
pub fn type_name(name: &str) -> String {
    Path::new(name)
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_uppercase()
}
pub fn guide(q: &Value) -> Result<()> {
    let p = support::resource(if q["browser"] == true {
        "browser/README.md"
    } else {
        "README.md"
    })?;
    open(1, &p, false)
}
pub fn ras_entries() -> Vec<String> {
    Vec::new()
}
pub fn dial(_: &Value, _: &model::Settings) -> Result<()> {
    anyhow::bail!("Use the system network settings to connect a VPN")
}
pub fn play(path: &str) -> Result<()> {
    ensure!(
        Path::new(path).is_absolute()
            && Path::new(path).is_file()
            && path.to_ascii_lowercase().ends_with(".wav"),
        "Choose a WAV file"
    );
    if cfg!(target_os = "macos") {
        launch(Command::new("/usr/bin/afplay").arg(path))
    } else {
        launch(Command::new("paplay").arg(path))
            .or_else(|_| launch(Command::new("aplay").arg(path)))
    }
}

// Only the opaque key is persisted. Keep secrets out of command lines and JSON.
#[cfg(not(test))]
fn vault(key: &str, pass: Option<&str>) -> Result<String> {
    let id = CString::new(key)?;
    let value = pass.map(CString::new).transpose()?;
    owned(unsafe {
        nut_secret(
            id.as_ptr(),
            value.as_ref().map_or(std::ptr::null(), |p| p.as_ptr()),
        )
    })
    .context("Unlock the system keychain or Secret Service and try again")
}
#[cfg(test)]
fn vault(key: &str, pass: Option<&str>) -> Result<String> {
    use std::{
        collections::HashMap,
        sync::{LazyLock, Mutex},
    };
    static TEMP: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);
    let mut items = TEMP.lock().unwrap();
    if let Some(v) = pass {
        items.insert(key.into(), v.into());
        return Ok(String::new());
    }
    items.get(key).cloned().context("Missing test credential")
}
pub fn seal(value: &str) -> Result<Value> {
    use std::io::Read;
    let mut bytes = [0u8; 16];
    fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    let key = format!("{:032x}", u128::from_ne_bytes(bytes));
    vault(&key, Some(value))?;
    Ok(json!({"key":key}))
}
pub fn password(blob: &Value) -> Result<String> {
    if blob.is_null() {
        return Ok(String::new());
    }
    let id = blob["key"]
        .as_str()
        .filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .context("Invalid keychain reference")?;
    vault(id, None)
}

fn finish(m: &mut Manager) -> Result<()> {
    for (source, c) in std::mem::take(&mut m.completed) {
        if cfg!(feature = "ui-test") {
            continue;
        }
        let job = source.file(&m.data.jobs);
        let label = job.map_or(source.label(), |j| j.name.as_str());
        if let Some(j) = job {
            let path = j.folder.join(&j.name);
            let scanner = &m.data.settings.display["options"]["virus"];
            if let Some(exe) = scanner["path"].as_str().filter(|s| !s.is_empty()) {
                let args = scanner["args"].as_str().unwrap_or_default();
                if confirm(&format!("Scan {} with {exe} {args}?", path.display())) {
                    ensure!(
                        Path::new(exe).is_absolute() && Path::new(exe) != path,
                        "Invalid scanner"
                    );
                    let mut cmd = Command::new(exe);
                    for arg in args.split_whitespace() {
                        cmd.arg(
                            arg.trim_matches('"')
                                .replace("[File]", &path.to_string_lossy()),
                        );
                    }
                    if !args.contains("[File]") {
                        cmd.arg(&path);
                    }
                    launch(&mut cmd)?;
                }
            }
        }
        if c.dialog {
            continue;
        }
        if c.exit
            && !m
                .data
                .jobs
                .iter()
                .any(|j| matches!(j.state, State::Running | State::Queued))
        {
            m.exit = true
        }
        if !c.file.is_empty() && confirm(&format!("{label}\nOpen {}?", c.file)) {
            open(1, Path::new(&c.file), false)?
        }
        if matches!(c.power.as_str(), "shutdown" | "restart" | "sleep")
            && confirm(&format!("{label}\nRequest system {} now?", c.power))
        {
            #[cfg(target_os = "macos")]
            launch(
                Command::new("/usr/bin/osascript")
                    .arg("-e")
                    .arg(match c.power.as_str() {
                        "sleep" => "tell application \"System Events\" to sleep",
                        "restart" => "tell application \"System Events\" to restart",
                        _ => "tell application \"System Events\" to shut down",
                    }),
            )?;
            #[cfg(target_os = "linux")]
            launch(Command::new("systemctl").arg(match c.power.as_str() {
                "sleep" => "suspend",
                "restart" => "reboot",
                _ => "poweroff",
            }))?;
        }
    }
    for p in m.reveals.drain(..) {
        reveal(&p, true)?
    }
    Ok(())
}
