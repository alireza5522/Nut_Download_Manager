#![cfg_attr(windows, windows_subsystem = "windows")]

mod actions;
mod config;
#[cfg(windows)]
mod grab;
mod http;
#[cfg(test)]
mod integration;
mod locale;
mod model;
mod network;
mod preview;
#[cfg(unix)]
mod profile;
mod proxy;
mod queue;
mod quota;
mod support;
mod transfer;
#[cfg(windows)]
mod tray;
#[cfg(unix)]
mod unix;

use anyhow::{Context, Result, ensure};
use model::{Manager, State};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
};

#[cfg(windows)]
include!("windows_desktop.rs");
#[cfg(unix)]
use unix::*;

#[cfg(unix)]
fn main() -> Result<()> {
    unix::run()
}

fn toolbar_themes() -> Result<Value> {
    let mut themes = vec![];
    for file in fs::read_dir(toolbar_folder()?)?.flatten().take(100) {
        let path = file.path();
        if path.extension().is_none_or(|s| s != "json")
            || !file.file_type()?.is_file()
            || file.metadata()?.len() > 8192
        {
            continue;
        }
        if let Ok(theme) = serde_json::from_slice::<Value>(&fs::read(path)?)
            && theme["name"]
                .as_str()
                .is_some_and(|s| !s.trim().is_empty() && s.len() <= 80)
            && theme["colors"].as_array().is_some_and(|a| {
                (1..=32).contains(&a.len())
                    && a.iter().all(|c| {
                        c.as_str().is_some_and(|s| {
                            s.len() == 7
                                && s.starts_with('#')
                                && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
                        })
                    })
            })
        {
            themes.push(json!({"name":theme["name"],"colors":theme["colors"]}));
        }
    }
    Ok(json!(themes))
}
#[cfg(windows)]
type WindowId = HWND;
fn execute(m: &mut Manager, h: WindowId, q: &Value) -> Result<Value> {
    let op = q["op"].as_str().context("Command")?;
    let mut reply = json!({"ok":op});
    match op {
        "init" => {}
        "networkList" => reply["adapters"] = json!(network::adapters()?),
        "networkSave" => {
            let cfg: Option<network::Config> = serde_json::from_value(q["network"].clone())?;
            if let Some(c) = &cfg {
                c.validate()?;
            }
            if q["draft"] == true {
                reply["network"] = json!(cfg);
            } else if let Some(id) = q["id"].as_str() {
                let job = m
                    .data
                    .jobs
                    .iter_mut()
                    .find(|j| j.id == id)
                    .context("Download no longer exists")?;
                job.network = cfg;
                m.save()?;
            } else {
                let mut settings = m.data.settings.clone();
                settings.network = cfg.context("Missing network settings")?;
                m.settings(settings)?;
            }
        }
        "configInfo" => {
            reply["parts"] = json!(m.default_parts());
            reply["ras"] = json!(config::ras_entries());
        }
        "optionDone" => {
            reply["sender"] = q["sender"].clone();
            reply["data"] = config::subresult(q)?;
        }
        "chooseOption" => reply["path"] = json!(config::pick(h, q)?),
        "playSound" => config::play(q["path"].as_str().context("WAV")?)?,
        "dialApply" => config::dial(q, &m.data.settings)?,
        "refreshIntegration" => {
            m.publish_browser(q, q["extensions"].as_str().unwrap_or_default())?;
        }
        "clipboard" => {
            reply["text"] = json!(read_links(h)?);
            reply["batch"] = q["batch"].clone();
        }
        "export" => {
            let text = export_data(&m.data.jobs, q)?;
            reply["saved"] = json!(export_list(h, &text, q["format"] == "ef2")?);
        }
        "import" => {
            let (text, referers) = import_links(h, q["format"] == "ef2")?;
            reply["text"] = json!(text);
            reply["referers"] = referers;
            reply["batch"] = json!(true);
        }
        "categorySave" => {
            actions::category(m, q)?;
            reply["id"] = q["id"].clone();
        }
        "createQueue" => {
            let name = q["name"].as_str().context("Queue name")?.to_owned();
            let id = m.schedule(queue::Queue {
                id: String::new(),
                name,
                ..Default::default()
            })?;
            if let Some(ids) = q.get("ids") {
                m.assign(&serde_json::from_value::<Vec<String>>(ids.clone())?, &id)?;
            }
            reply["id"] = json!(id);
        }
        "updateFile" => m.update_file(q)?,
        "showCompletion" => {
            let enabled = q["enabled"]
                .as_bool()
                .context("Missing completion preference")?;
            let mut settings = m.data.settings.clone();
            settings.display["options"]["showComplete"] = json!(enabled);
            m.settings(settings)?;
        }
        "typeName" | "openFile" | "openWith" => {
            let j = m
                .data
                .jobs
                .iter()
                .find(|j| Some(j.id.as_str()) == q["id"].as_str())
                .context("No such download")?;
            if op == "typeName" {
                reply["text"] = json!(actions::type_name(&j.name));
            } else {
                ensure!(j.state == State::Finished, "Download not complete");
                actions::open(h, &j.folder.join(&j.name), op == "openWith")?;
            }
        }
        "copyText" => copy_url(h, q["text"].as_str().context("Text")?)?,
        "tell" | "support" | "updates" | "home" => support::open(h, op)?,
        "donations" => reply["addresses"] = support::donations()?,
        "guideImage" => {
            static IMAGES: std::sync::LazyLock<Value> = std::sync::LazyLock::new(|| {
                serde_json::from_str(include_str!("../ui/help-images.json"))
                    .expect("help illustrations")
            });
            let key = q["key"].as_str().context("Unknown help image")?;
            reply["key"] = json!(key);
            reply["data"] = IMAGES.get(key).context("Unknown help image")?.clone();
        }
        #[cfg(unix)]
        "guide" => unix::guide(q)?,
        #[cfg(windows)]
        "guide" => {
            let exe = std::env::current_exe()?;
            let dir = exe.parent().context("App directory")?;
            {
                let path = if q["browser"] == true {
                    dir.join("browser/README.md")
                } else {
                    dir.join("README.md")
                };
                ensure!(path.is_file(), "README.md");
                std::process::Command::new(
                    std::path::PathBuf::from(
                        std::env::var_os("SystemRoot").context("Windows path")?,
                    )
                    .join("System32/notepad.exe"),
                )
                .arg(path)
                .spawn()?;
            }
        }
        "chooseFont" => choose_font(m, h)?,
        "lookTools" => reply["themes"] = toolbar_themes()?,
        "toolsFolder" => reveal(&toolbar_folder()?, false)?,
        "quit" => m.exit = true,
        "add" => m.add_with(
            serde_json::from_value(q.clone())?,
            serde_json::from_value(q.clone())?,
        )?,
        "settings" => {
            let prev = m.data.settings.display["startup"]
                .as_bool()
                .unwrap_or_default();
            let next = q["data"]["display"]["startup"]
                .as_bool()
                .unwrap_or_default();
            let mut settings: model::Settings = serde_json::from_value(q["data"].clone())?;
            settings.validate()?;
            config::prepare(&mut settings, q)?;
            let quota = q
                .get("quota")
                .map(|v| serde_json::from_value::<quota::Quota>(v.clone()))
                .transpose()?;
            if let Some(ref v) = quota {
                v.validate()?;
            }
            if prev != next {
                startup(next)?;
            }
            m.settings(settings)?;
            let s = &m.data.settings;
            m.publish_browser(&s.display["options"], &s.extensions)?;
            if let Some(v) = quota {
                m.set_quota(v)?;
            }
        }
        "schedule" => reply["id"] = json!(m.schedule(serde_json::from_value(q["data"].clone())?)?),
        "systemProxy" => reply["proxy"] = proxy::system_info(),
        "toggle" => {
            m.manual_queue(
                q["id"].as_str().context("Queue")?,
                q["on"].as_bool().context("Queue state")?,
            )?;
            m.save()?;
        }
        "removeQueue" => m.remove_queue(q["id"].as_str().context("Queue")?)?,
        "assign" => m.assign(
            &serde_json::from_value::<Vec<String>>(q["ids"].clone())?,
            q["id"].as_str().context("Queue")?,
        )?,
        "quota" => m.set_quota(serde_json::from_value(q["data"].clone())?)?,
        "fileSettings" => m.file_settings(
            q["id"].as_str().context("File")?,
            q["limit"].as_u64().context("Speed")?,
            q["reveal"].as_bool().unwrap_or_default(),
            q["remember"].as_bool().unwrap_or(true),
            serde_json::from_value(q["completion"].clone())?,
        )?,
        #[cfg(unix)]
        "pickAfter" | "savePath" => {
            if let Some(path) = unix::pick(
                h,
                if op == "savePath" { "save" } else { "any" },
                q["path"].as_str().unwrap_or(""),
            )? {
                reply["path"] = json!(path);
            }
        }
        #[cfg(windows)]
        "pickAfter" => unsafe {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            if d.Show(Some(h)).is_ok() {
                reply["path"] = json!(
                    CoTaskMemPWSTR::from(d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?)
                        .to_string()
                );
            }
        },
        #[cfg(windows)]
        "savePath" => {
            let path = Path::new(q["path"].as_str().context("Path")?);
            unsafe {
                let picker: IFileSaveDialog =
                    CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
                picker.SetOptions(
                    picker.GetOptions()?
                        | FOS_FORCEFILESYSTEM
                        | FOS_PATHMUSTEXIST
                        | FOS_DONTADDTORECENT,
                )?;
                if let Some(dir) = path.parent() {
                    let item: windows::core::Result<IShellItem> =
                        SHCreateItemFromParsingName(&HSTRING::from(dir.as_os_str()), None);
                    if let Ok(item) = item {
                        let _ = picker.SetFolder(&item);
                    }
                }
                picker.SetFileName(&HSTRING::from(path.file_name().unwrap_or_default()))?;
                if picker.Show(Some(h)).is_ok() {
                    let name = picker.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
                    reply["path"] = json!(CoTaskMemPWSTR::from(name).to_string());
                }
            }
        }
        "browse" => {
            reply["folder"] = json!(choose_folder(h, q["folder"].as_str().unwrap_or_default())?)
        }
        "copy" => {
            let j = m
                .data
                .jobs
                .iter()
                .find(|j| Some(j.id.as_str()) == q["id"].as_str())
                .context("No such download")?;
            copy_url(h, &j.url)?;
        }
        "reveal" => {
            if let Some(id) = q["id"].as_str() {
                let j = m
                    .data
                    .jobs
                    .iter()
                    .find(|j| j.id == id)
                    .context("No such download")?;
                if j.state == State::Finished {
                    reveal(&j.folder.join(&j.name), true)?;
                } else {
                    reveal(&j.folder, false)?;
                }
            } else {
                reveal(&m.data.settings.folder, false)?;
            }
        }
        _ => {
            let ids: Vec<String> =
                serde_json::from_value(q.get("ids").cloned().unwrap_or_else(|| json!([])))?;
            m.action(op, &ids)?;
        }
    }
    Ok(reply)
}

fn draft(raw: &str) -> Option<Value> {
    if http::Url::parse(raw).is_ok() {
        return Some(json!({"url":raw}));
    }
    let data: Value = serde_json::from_str(raw).ok()?;
    let url = data["url"].as_str()?;
    http::Url::parse(url).ok()?;
    let route: Option<proxy::Proxy> = serde_json::from_value(data["proxy"].clone()).ok()?;
    if let Some(p) = &route {
        p.validate().ok()?;
    }
    if let Some(links) = data["links"].as_array().filter(|l| !l.is_empty()) {
        if links.len() > 500 {
            return None;
        }
        for v in links {
            http::Url::parse(v.as_str()?).ok()?;
        }
        return Some(json!({"url":url,"links":links,"proxy":route,"browser":true}));
    }
    Some(
        json!({"url":url,"proxy":route,"browser":data["clipboard"]!=true,"clipboard":data["clipboard"]==true}),
    )
}

fn clipboard_links(s: &str) -> String {
    s.split_whitespace()
        .map(|s| s.trim_matches(['<', '>', '"']))
        .filter(|s| http::Url::parse(s).is_ok())
        .take(500)
        .collect::<Vec<_>>()
        .join("\n")
}

fn export_data(jobs: &[model::Job], q: &Value) -> Result<String> {
    let ids: Vec<String> = serde_json::from_value(q["ids"].clone())?;
    let mut text = String::new();
    for job in jobs {
        let include = match q["scope"].as_str() {
            Some("all") => true,
            Some("selected") => ids.contains(&job.id),
            Some("queue") => job.state != State::Finished && q["queue"] == job.queue,
            _ => anyhow::bail!("Unknown export scope"),
        };
        if !include {
            continue;
        }
        if q["format"] == "ef2" {
            text.push_str(&format!(
                "<\r\n{}\r\nfilename: {}\r\n>\r\n",
                job.url, job.name
            ));
        } else {
            text.push_str(&job.url);
            text.push_str("\r\n");
        }
    }
    ensure!(!text.is_empty(), "No files to export");
    Ok(text)
}

fn import_text(text: &str, ef2: bool) -> Result<String> {
    let urls: Vec<_> = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|s| http::Url::parse(s).is_ok())
        .collect();
    ensure!(!urls.is_empty(), "No HTTP or HTTPS links found");
    ensure!(urls.len() <= 500, "Choose up to 500 links");
    if ef2 {
        ensure!(text.contains('<') && text.contains('>'), "Invalid EF2 file");
    }
    Ok(urls.join("\n"))
}
fn ef2_referers(text: &str) -> Value {
    let mut map = json!({});
    let mut current = None;
    for line in text.lines().map(str::trim) {
        if line == "<" || line == ">" {
            current = None;
        } else if http::Url::parse(line).is_ok() {
            current = Some(line);
        } else if let Some(url) = current
            && let Some((key, value)) = line.split_once(':')
            && key.eq_ignore_ascii_case("referer")
            && http::Url::parse(value.trim()).is_ok()
        {
            map[url] = json!(value.trim());
        }
    }
    map
}

// Completion events are consumed once per successful file. Queue actions and
// restored history must never create a second window for the same transfer.
fn completion_windows(m: &Manager) -> Vec<(String, Option<Value>)> {
    let lang = m.data.settings.lang.as_str();
    m.completed
        .iter()
        .filter_map(|(source, action)| {
            let job = source.file(&m.data.jobs)?;
            let dialog = action.dialog.then(|| {
                let title = if lang == "fa" {
                    "پایان دانلود"
                } else {
                    locale::label(lang, "Download complete")
                };
                json!({"kind":"complete","title":title,"id":job.id})
            });
            Some((job.id.clone(), dialog))
        })
        .collect()
}
fn dimensions(kind: &str) -> Result<(i32, i32)> {
    Ok(match kind {
        "guide" => (958, 660),
        "donate" => (545, 338),
        "properties" => (556, 565),
        "category" => (564, 354),
        "limiter" => (526, 174),
        "customTools" => (702, 242),
        "columns" => (406, 342),
        "settings" => (568, 618),
        "optKeys" => (557, 466),
        "optMenu" => (572, 220),
        "optPanels" => (670, 596),
        "optExceptions" => (492, 362),
        "optProgress" => (468, 288),
        "optVirus" => (756, 465),
        "optConnection" => (385, 177),
        "optLogin" => (524, 187),
        "optAddress" => (537, 92),
        "optProxy" => (420, 182),
        "optExtra" => (420, 230),
        "schedule" => (820, 570),
        "progress" => (714, 537),
        "complete" => (530, 265),
        "network" => (774, 526),
        "add" => (640, 114),
        "spare" => (554, 350),
        "batch" => (930, 670),
        "pattern" => (550, 474),
        "clipboardError" => (480, 146),
        "export" => (374, 94),
        "drop" => (54, 66),
        "file" => (620, 313),
        _ => anyhow::bail!("Unknown dialog"),
    })
}

#[derive(serde::Serialize)]
struct WindowLibrary<'a> {
    jobs: &'a [model::Job],
    settings: &'a model::Settings,
    quota: &'a quota::Quota,
    queues: &'a [queue::Queue],
}
#[derive(serde::Serialize)]
struct WindowMessage<'a> {
    reply: &'a Value,
    params: &'a Value,
    drafts: &'a [Value],
    #[serde(skip_serializing_if = "Option::is_none")]
    dictionary: Option<&'a Value>,
    library: WindowLibrary<'a>,
}
