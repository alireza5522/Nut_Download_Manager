#![windows_subsystem = "windows"]
mod actions;
mod grab;
mod locale;
mod preview;
mod support;
mod tray;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled};
thread_local! {
    static CONTROLLERS: std::cell::RefCell<std::collections::HashMap<usize, ICoreWebView2Controller>> = Default::default();
    static CLOSED: std::cell::RefCell<Vec<HWND>> = const { std::cell::RefCell::new(Vec::new()) };
}
fn resized(h: HWND) {
    // Native resize and dialog loops dispatch WM_SIZE without going through desktop().
    if let Some(c) = CONTROLLERS.with(|v| v.borrow().get(&(h.0 as usize)).cloned()) {
        let _ = bounds(h, &c);
    }
}
mod config;
mod http;
#[cfg(test)]
mod integration;
mod model;
mod network;
mod proxy;
mod queue;
mod quota;
mod transfer;

use anyhow::{Context, Result, ensure};
use model::{Manager, State};
use serde_json::{Value, json};
use std::{
    fs::{self, OpenOptions},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::mpsc,
};
use webview2_com::{
    CoTaskMemPWSTR, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, Microsoft::Web::WebView2::Win32::*,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler, WebMessageReceivedEventHandler,
};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, LibraryLoader::GetModuleHandleW},
        UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Interface, PCWSTR, PWSTR, w},
};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;

const CLASS: PCWSTR = if cfg!(feature = "ui-test") {
    w!("Nut.Downloads.QA.1")
} else {
    w!("Nut.Downloads.Main.1")
};
const TITLE: PCWSTR = w!("Nut Download Manager");
const COMMAND: u32 = WM_APP + 10;
const LINK: usize = 0x4e555432;
static DRAFTS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

#[cfg(feature = "ui-test")]
fn test_port() -> Option<u16> {
    std::env::var("NUT_UI_VERIFY").ok()?.parse().ok()
}
fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if let Err(e) = run() {
            MessageBoxW(
                None,
                &HSTRING::from(format!("{e:#}")),
                TITLE,
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

fn taskbar_created() -> u32 {
    static MSG: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}
unsafe extern "system" fn window_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            message if message != 0 && message == taskbar_created() => {
                let _ = PostMessageW(Some(h), WM_APP + 22, WPARAM(0), LPARAM(0));
                LRESULT(0)
            }
            tray::FILE_CALLBACK => {
                if let Some(action) = tray::event(lp.0 as u32) {
                    let _ = PostMessageW(Some(h), tray::FILE_EVENT, WPARAM(action as usize), lp);
                }
                LRESULT(0)
            }
            tray::CALLBACK => {
                if let Some(action) = tray::event(lp.0 as u32) {
                    let _ = PostMessageW(Some(h), tray::EVENT, WPARAM(action as usize), lp);
                }
                LRESULT(0)
            }
            WM_COPYDATA if lp.0 != 0 => {
                let input = &*(lp.0 as *const COPYDATASTRUCT);
                if input.dwData == LINK
                    && (1..=30000).contains(&input.cbData)
                    && !input.lpData.is_null()
                {
                    let raw = std::slice::from_raw_parts(
                        input.lpData.cast::<u8>(),
                        input.cbData as usize,
                    );
                    if let Ok(url) = std::str::from_utf8(raw)
                        && draft(url).is_some()
                        && let Ok(mut pending) = DRAFTS.lock()
                        && pending.len() < 100
                    {
                        pending.push(url.to_owned());
                        return LRESULT(1);
                    }
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = PostMessageW(Some(h), WM_APP + 21, WPARAM(0), LPARAM(0));
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                let m = &mut *(lp.0 as *mut MINMAXINFO);
                m.ptMinTrackSize = POINT { x: 620, y: 330 };
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let r = *(lp.0 as *const RECT);
                let _ = SetWindowPos(
                    h,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
                LRESULT(0)
            }
            WM_MOUSEACTIVATE => LRESULT(MA_ACTIVATE as isize),
            WM_SIZE => {
                resized(h);
                let _ = PostMessageW(Some(h), WM_APP + 2, WPARAM(0), LPARAM(0));
                LRESULT(0)
            }
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}
fn known_folder(id: &windows::core::GUID) -> Result<PathBuf> {
    let s = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)? };
    Ok(PathBuf::from(CoTaskMemPWSTR::from(s).to_string()))
}
fn bounds(h: HWND, c: &ICoreWebView2Controller) -> Result<()> {
    unsafe {
        let mut r = RECT::default();
        GetClientRect(h, &mut r)?;
        if r.right > 0 && r.bottom > 0 {
            let zoom = 96.0 / GetDpiForWindow(h).max(96) as f64;
            c.SetBoundsAndZoomFactor(r, zoom)?;
        }
    }
    Ok(())
}
fn environment(profile: PathBuf) -> Result<ICoreWebView2Environment> {
    let (tx, rx) = mpsc::channel();
    let profile = HSTRING::from(profile.as_os_str());
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &profile, None, &cb)
                .map_err(Into::into)
        }),
        Box::new(move |ok, env| {
            ok?;
            let _ = tx.send(env);
            Ok(())
        }),
    )
    .context("WebView2 Runtime")?;
    let env = rx.recv()?.context("Cannot initialize WebView2")?;
    Ok(env)
}
fn webview(h: HWND, env: ICoreWebView2Environment) -> Result<ICoreWebView2Controller> {
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| unsafe { env.CreateCoreWebView2Controller(h, &cb).map_err(Into::into) }),
        Box::new(move |ok, c| {
            ok?;
            let _ = tx.send(c);
            Ok(())
        }),
    )?;
    let c = rx.recv()?.context("Missing WebView2 controller")?;
    bounds(h, &c)?;
    unsafe {
        c.SetIsVisible(true)?;
    }
    Ok(c)
}

fn choose_folder(h: HWND, initial: &str) -> Result<Option<String>> {
    unsafe {
        let picker: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        picker.SetOptions(
            picker.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST,
        )?;
        let item: windows::core::Result<IShellItem> =
            SHCreateItemFromParsingName(&HSTRING::from(initial), None);
        if let Ok(item) = item {
            let _ = picker.SetFolder(&item);
        }
        if picker.Show(Some(h)).is_err() {
            return Ok(None);
        }
        let s = picker.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        Ok(Some(CoTaskMemPWSTR::from(s).to_string()))
    }
}

fn reveal(p: &Path, select: bool) -> Result<()> {
    ensure!(p.exists(), "Path does not exist");
    let path = HSTRING::from(p.as_os_str());
    unsafe {
        if select {
            let item = ILCreateFromPathW(&path);
            ensure!(!item.is_null(), "Cannot select file");
            let r = SHOpenFolderAndSelectItems(item, None, 0);
            CoTaskMemFree(Some(item.cast()));
            r?;
        } else {
            ensure!(p.is_dir(), "Not a folder");
            let result = ShellExecuteW(None, w!("open"), &path, None, None, SW_SHOWNORMAL);
            ensure!(result.0 as isize > 32, "Cannot open folder");
        }
    }
    Ok(())
}

fn copy_url(h: HWND, url: &str) -> Result<()> {
    use windows_sys::Win32::{
        Foundation::GlobalFree,
        System::{DataExchange::*, Memory::*},
    };
    let data = http::wide(url);
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
        ensure!(!mem.is_null(), "Clipboard allocation failed");
        let dest = GlobalLock(mem).cast::<u16>();
        if dest.is_null() {
            GlobalFree(mem);
            anyhow::bail!("Clipboard unavailable");
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), dest, data.len());
        GlobalUnlock(mem);
        if OpenClipboard(h.0) == 0 {
            GlobalFree(mem);
            anyhow::bail!("Clipboard in use");
        }
        // CF_UNICODETEXT. Ownership transfers to Windows on success.
        let ok = EmptyClipboard() != 0 && !SetClipboardData(13, mem).is_null();
        CloseClipboard();
        if !ok {
            GlobalFree(mem);
            anyhow::bail!("Clipboard unavailable");
        }
    }
    Ok(())
}

fn choose_font(m: &mut Manager, h: HWND) -> Result<()> {
    use windows::Win32::{Graphics::Gdi::LOGFONTW, UI::Controls::Dialogs::*};
    let mut settings = m.data.settings.clone();
    let d = &mut settings.display;
    unsafe {
        let dpi = GetDpiForWindow(h) as i32;
        let mut font = LOGFONTW {
            lfHeight: -(d["font"].as_i64().unwrap_or(13) as i32 * dpi + 48) / 96,
            lfWeight: d["fontWeight"].as_i64().unwrap_or(400) as i32,
            lfItalic: u8::from(d["italic"] == true),
            ..Default::default()
        };
        for (out, ch) in font.lfFaceName.iter_mut().take(31).zip(
            d["fontFamily"]
                .as_str()
                .unwrap_or("Segoe UI")
                .encode_utf16(),
        ) {
            *out = ch;
        }
        let mut chooser = CHOOSEFONTW {
            lStructSize: size_of::<CHOOSEFONTW>() as u32,
            hwndOwner: h,
            lpLogFont: &mut font,
            Flags: CF_SCREENFONTS
                | CF_INITTOLOGFONTSTRUCT
                | CF_LIMITSIZE
                | CF_NOVERTFONTS
                | CF_FORCEFONTEXIST,
            nSizeMin: 6,
            nSizeMax: 48,
            ..Default::default()
        };
        if !ChooseFontW(&mut chooser).as_bool() {
            let code = CommDlgExtendedError();
            ensure!(code.0 == 0, "Font dialog error {}", code.0);
            return Ok(());
        }
        let name = String::from_utf16_lossy(&font.lfFaceName);
        d["fontFamily"] = json!(name.split('\0').next().unwrap_or("Segoe UI"));
        d["font"] = json!((chooser.iPointSize * 96 + 360) / 720);
        d["fontWeight"] = json!(font.lfWeight);
        d["italic"] = json!(font.lfItalic != 0);
    }
    m.settings(settings)
}
fn toolbar_folder() -> Result<PathBuf> {
    let dir = known_folder(&FOLDERID_LocalAppData)?.join(if cfg!(feature = "ui-test") {
        "NutBuild/qa/Toolbars"
    } else {
        "Nut/Toolbars"
    });
    fs::create_dir_all(&dir)?;
    Ok(dir)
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
fn execute(m: &mut Manager, h: HWND, q: &Value) -> Result<Value> {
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
        "systemProxy" => reply["proxy"] = proxy::windows_info(),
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
        "pickAfter" => unsafe {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            if d.Show(Some(h)).is_ok() {
                reply["path"] = json!(
                    CoTaskMemPWSTR::from(d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?)
                        .to_string()
                );
            }
        },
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

// UIPI can block Firefox's normal-integrity helper when Explorer runs elevated.
// Scope the handoff to this profile and this particular running window.
fn browser_slot(root: &Path, h: HWND) -> PathBuf {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    root.join(format!("browser-{pid}-{:x}.request", h.0 as usize))
}

fn forward_browser(slot: &Path, raw: &str) -> Result<()> {
    use std::{io::Write, thread::sleep, time::Duration};
    let temp = slot.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    let result = (|| -> Result<()> {
        file.write_all(raw.as_bytes())?;
        drop(file);
        // Publish only complete data, without replacing another sender's request.
        for _ in 0..60 {
            match fs::hard_link(&temp, slot) {
                Ok(()) => return Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(e.into()),
            }
        }
        anyhow::bail!("Nut is busy receiving another browser link")
    })();
    let _ = fs::remove_file(temp);
    result
}

fn receive_browser(slot: &Path) {
    use std::io::Read;
    if !fs::symlink_metadata(slot).is_ok_and(|m| m.is_file()) {
        return;
    }
    let Ok(mut pending) = DRAFTS.lock() else {
        return;
    };
    if pending.len() >= 100 {
        return;
    }
    let mut raw = String::new();
    let Ok(file) = OpenOptions::new()
        .read(true)
        .custom_flags(windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(slot)
    else {
        return;
    };
    let read = file.take(30001).read_to_string(&mut raw);
    if fs::remove_file(slot).is_ok()
        && read.is_ok()
        && raw.len() <= 30000
        && draft(&raw).is_some_and(|d| d["browser"] == true)
    {
        pending.push(raw);
    }
}

fn run() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let root = known_folder(&FOLDERID_LocalAppData)?.join(if cfg!(feature = "ui-test") {
        "NutBuild/qa"
    } else {
        "Nut"
    });
    #[cfg(feature = "ui-test")]
    let root = if let Some(port) = test_port() {
        root.join(format!("verify-{port}"))
    } else {
        root
    };
    fs::create_dir_all(&root)?;
    let arg = std::env::args().nth(1);
    let parsed = arg.as_deref().and_then(draft);
    let from_browser = parsed.as_ref().is_some_and(|d| d["browser"] == true);
    let link = parsed.and(arg);
    let _guard = match OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .share_mode(0)
        .open(root.join("active.lock"))
    {
        Ok(f) => f,
        Err(e) => {
            unsafe {
                if let Ok(h) = FindWindowW(CLASS, None) {
                    if let Some(url) = link.as_ref() {
                        let packet = COPYDATASTRUCT {
                            dwData: LINK,
                            cbData: url.len() as u32,
                            lpData: url.as_ptr().cast_mut().cast(),
                        };
                        let mut received = 0;
                        SetLastError(ERROR_SUCCESS);
                        let sent = SendMessageTimeoutW(
                            h,
                            WM_COPYDATA,
                            WPARAM(0),
                            LPARAM(&packet as *const _ as isize),
                            SMTO_ABORTIFHUNG,
                            3000,
                            Some(&mut received),
                        );
                        if sent.0 == 0 && GetLastError() == ERROR_ACCESS_DENIED && from_browser {
                            return forward_browser(&browser_slot(&root, h), url);
                        }
                        ensure!(received == 1, "Cannot send link to Nut");
                        if from_browser {
                            return Ok(());
                        }
                    }
                    if IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool() {
                        let _ = ShowWindow(h, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(h);
                    return Ok(());
                }
            }
            return Err(e.into());
        }
    };
    if let Some(url) = link {
        DRAFTS.lock().unwrap().push(url);
    }
    let folder = if cfg!(feature = "ui-test") {
        root.join("files")
    } else {
        known_folder(&FOLDERID_Downloads)?
    };
    let mut manager = Manager::load(root.clone(), folder)?;
    // Make the saved browser preferences available on first install/upgrade,
    // even if the user never opens the settings dialog.
    #[cfg(not(feature = "ui-test"))]
    {
        let settings = &manager.data.settings;
        let _ = manager.publish_browser(&settings.display["options"], &settings.extensions);
    }
    let h = unsafe {
        let module = HINSTANCE(GetModuleHandleW(None)?.0);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: module,
            lpszClassName: CLASS,
            hIcon: LoadIconW(Some(module), PCWSTR(1usize as _)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let width = 1190.min(sw * 95 / 100);
        let height = 572.min(sh * 88 / 100);
        CreateWindowExW(
            Default::default(),
            CLASS,
            TITLE,
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            (sw - width) / 2,
            (sh - height) / 2,
            width,
            height,
            None,
            None,
            Some(module),
            None,
        )?
    };
    desktop(h, &mut manager, root, from_browser)?;
    manager.shutdown()
}
fn attach(
    h: HWND,
    main: HWND,
    env: ICoreWebView2Environment,
    tx: mpsc::Sender<(HWND, Value)>,
    params: Value,
) -> Result<Screen> {
    let c = webview(h, env)?;
    let view = unsafe { c.CoreWebView2()? };

    unsafe {
        if h != main
            && let Ok(renderer) = view.cast::<ICoreWebView2_19>()
        {
            let _ = renderer.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
        }
        let settings = view.Settings()?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        if let Ok(browser) = settings.cast::<ICoreWebView2Settings3>() {
            browser.SetAreBrowserAcceleratorKeysEnabled(false)?;
        }
        settings.SetIsStatusBarEnabled(false)?;
        let mut token = 0;
        // Only the embedded document may interact with the local command bridge.
        let mut initial = true;
        view.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let mut uri = PWSTR::null();
                    a.Uri(&mut uri)?;
                    let url = CoTaskMemPWSTR::from(uri).to_string();
                    if initial && (url == "about:blank" || url.starts_with("data:text/html")) {
                        initial = false;
                    } else {
                        a.SetCancel(true)?;
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, a| {
                if let Some(a) = a {
                    a.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let mut s = PWSTR::null();
                    a.Source(&mut s)?;
                    if CoTaskMemPWSTR::from(s).to_string() != "about:blank" {
                        return Ok(());
                    }
                    let mut s = PWSTR::null();
                    a.WebMessageAsJson(&mut s)?;
                    let text = CoTaskMemPWSTR::from(s).to_string();
                    if let Ok(q) = serde_json::from_str(&text) {
                        let _ = tx.send((h, q));
                        let _ = PostMessageW(Some(main), COMMAND, WPARAM(0), LPARAM(0));
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        let html = if h == main {
            include_str!(concat!(env!("OUT_DIR"), "/main.html"))
        } else {
            include_str!(concat!(env!("OUT_DIR"), "/nut.html"))
        };
        #[cfg(feature = "ui-test")]
        let html = if let Some(port) = test_port() {
            std::borrow::Cow::Owned(html.replace(
                "</body>",
                &format!(
                    "<script>const qaPort={port},trayOnly={};{}</script></body>",
                    std::env::var_os("NUT_TEST_TRAY").is_some(),
                    include_str!("../tests/nut-ui.js")
                ),
            ))
        } else {
            std::borrow::Cow::Borrowed(html)
        };
        #[cfg(feature = "ui-test")]
        let html: &str = &html;
        view.NavigateToString(&HSTRING::from(html))?;
    }
    CONTROLLERS.with(|v| v.borrow_mut().insert(h.0 as usize, c.clone()));
    Ok(Screen {
        owner: None,
        shown: h == main,
        opened: std::time::Instant::now(),
        preview: preview::Session::default(),
        h,
        c,
        view,
        params,
        ready: false,
    })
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

fn startup(on: bool) -> Result<()> {
    use windows_sys::Win32::System::Registry::*;
    ensure!(
        !cfg!(feature = "ui-test"),
        "Startup disabled in test builds"
    );
    unsafe {
        let mut key = std::ptr::null_mut();
        let name = w!("Nut Download Manager");
        let run = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        ensure!(
            RegOpenKeyExW(HKEY_CURRENT_USER, run.0, 0, KEY_SET_VALUE, &mut key) == 0,
            "Cannot access startup settings"
        );
        let result = if on {
            let value = http::wide(&format!("\"{}\"", std::env::current_exe()?.display()));
            RegSetValueExW(
                key,
                name.0,
                0,
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * 2) as u32,
            )
        } else {
            RegDeleteValueW(key, name.0)
        };
        RegCloseKey(key);
        ensure!(
            result == 0 || (!on && result == 2),
            "Cannot change startup settings"
        );
    }
    Ok(())
}

fn clipboard_links(s: &str) -> String {
    s.split_whitespace()
        .map(|s| s.trim_matches(['<', '>', '"']))
        .filter(|s| http::Url::parse(s).is_ok())
        .take(500)
        .collect::<Vec<_>>()
        .join("\n")
}
fn read_links(h: HWND) -> Result<String> {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    unsafe {
        ensure!(OpenClipboard(h.0) != 0, "Clipboard busy");
        let mem = GetClipboardData(13);
        let mut links = String::new();
        if !mem.is_null() {
            let size = GlobalSize(mem);
            let ptr = GlobalLock(mem).cast::<u16>();
            if !ptr.is_null() {
                let chars = std::slice::from_raw_parts(ptr, (size / 2).min(1_000_000));
                let s = String::from_utf16_lossy(
                    &chars[..chars.iter().position(|&x| x == 0).unwrap_or(chars.len())],
                );
                GlobalUnlock(mem);
                links = clipboard_links(&s);
            }
        }
        CloseClipboard();
        Ok(links)
    }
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
fn export_list(h: HWND, text: &str, ef2: bool) -> Result<bool> {
    unsafe {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
        d.SetFileName(if ef2 {
            w!("Nut-downloads.ef2")
        } else {
            w!("Nut-downloads.txt")
        })?;
        d.SetDefaultExtension(if ef2 { w!("ef2") } else { w!("txt") })?;
        d.SetFileTypes(&[if ef2 {
            Common::COMDLG_FILTERSPEC {
                pszName: w!("NDM export file"),
                pszSpec: w!("*.ef2"),
            }
        } else {
            Common::COMDLG_FILTERSPEC {
                pszName: w!("Text file"),
                pszSpec: w!("*.txt"),
            }
        }])?;
        if d.Show(Some(h)).is_err() {
            return Ok(false);
        }
        let path =
            CoTaskMemPWSTR::from(d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?).to_string();
        fs::write(path, text)?;
    }
    Ok(true)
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
fn import_links(h: HWND, ef2: bool) -> Result<(String, Value)> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        d.SetFileTypes(&[
            if ef2 {
                Common::COMDLG_FILTERSPEC {
                    pszName: w!("NDM export file"),
                    pszSpec: w!("*.ef2"),
                }
            } else {
                Common::COMDLG_FILTERSPEC {
                    pszName: w!("Text file"),
                    pszSpec: w!("*.txt"),
                }
            },
            Common::COMDLG_FILTERSPEC {
                pszName: w!("All files"),
                pszSpec: w!("*.*"),
            },
        ])?;
        if d.Show(Some(h)).is_err() {
            return Ok((String::new(), json!({})));
        }
        let path =
            CoTaskMemPWSTR::from(d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?).to_string();
        ensure!(fs::metadata(&path)?.len() < 8_500_000, "File too large");
        let text = fs::read_to_string(path)?;
        Ok((
            import_text(&text, ef2)?,
            if ef2 { ef2_referers(&text) } else { json!({}) },
        ))
    }
}

struct Screen {
    owner: Option<HWND>,
    shown: bool,
    opened: std::time::Instant,
    preview: preview::Session,
    h: HWND,
    c: ICoreWebView2Controller,
    view: ICoreWebView2,
    params: Value,
    ready: bool,
}
impl Drop for Screen {
    fn drop(&mut self) {
        unsafe {
            CONTROLLERS.with(|v| v.borrow_mut().remove(&(self.h.0 as usize)));
            if let Some(owner) = self.owner {
                let _ = EnableWindow(owner, true);
            }
            let _ = self.c.Close();
        }
    }
}

const POPUP: PCWSTR = w!("Nut.Downloads.Dialog.2");
const DISMISS: u32 = WM_APP + 12;
unsafe extern "system" fn popup_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_CLOSE => {
                CLOSED.with(|v| v.borrow_mut().push(h));
                let _ = PostMessageW(Some(h), DISMISS, WPARAM(0), LPARAM(0));
                LRESULT(0)
            }
            WM_MOUSEACTIVATE => LRESULT(MA_ACTIVATE as isize),
            WM_SIZE => {
                resized(h);
                let _ = PostMessageW(Some(h), WM_APP + 2, WPARAM(0), LPARAM(0));
                LRESULT(0)
            }
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}
fn caption(h: HWND, dark: bool) {
    use windows::Win32::Graphics::Dwm::*;
    let color: u32 = if dark { 0x202020 } else { 0xf3f3f3 };
    unsafe {
        let _ = DwmSetWindowAttribute(
            h,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&(dark as u32) as *const u32).cast(),
            4,
        );
        let _ = DwmSetWindowAttribute(h, DWMWA_CAPTION_COLOR, (&color as *const u32).cast(), 4);
    }
}
fn size_popup(h: HWND, owner: HWND, width: i32, height: i32, title: &str) -> Result<()> {
    unsafe {
        let dpi = GetDpiForWindow(owner) as i32;
        let mut r = RECT::default();
        GetWindowRect(owner, &mut r)?;
        let mut bounds = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        let style = WINDOW_STYLE(GetWindowLongW(h, GWL_STYLE) as u32);
        AdjustWindowRectExForDpi(&mut bounds, style, false, Default::default(), dpi as u32)?;
        let mut info = windows::Win32::Graphics::Gdi::MONITORINFO {
            cbSize: std::mem::size_of::<windows::Win32::Graphics::Gdi::MONITORINFO>() as u32,
            ..Default::default()
        };
        use windows::Win32::Graphics::Gdi::*;
        let _ = GetMonitorInfoW(
            MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST),
            &mut info,
        );
        let work = info.rcWork;
        let w = (bounds.right - bounds.left).min(work.right - work.left);
        let hgt = (bounds.bottom - bounds.top).min(work.bottom - work.top);
        let x = ((r.left + r.right - w) / 2).clamp(work.left, work.right - w);
        let y = ((r.top + r.bottom - hgt) / 2).clamp(work.top, work.bottom - hgt);
        SetWindowPos(h, None, x, y, w, hgt, SWP_NOZORDER | SWP_NOACTIVATE)?;
        SetWindowTextW(h, &HSTRING::from(title))?;
    }
    Ok(())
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
fn dialog_style(kind: &str) -> WINDOW_STYLE {
    if kind == "drop" {
        WS_POPUP
    } else if kind == "progress" {
        WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU
    } else if matches!(kind, "batch" | "pattern" | "guide" | "donate") {
        WS_OVERLAPPEDWINDOW
    } else {
        WS_CAPTION | WS_SYSMENU
    }
}
fn popup(
    main: HWND,
    from: HWND,
    q: &Value,
    env: &ICoreWebView2Environment,
    tx: &mpsc::Sender<(HWND, Value)>,
    dark: bool,
) -> Result<Screen> {
    let kind = q["kind"].as_str().context("Dialog")?;
    let (w, h) = dimensions(kind)?;
    unsafe {
        let module = HINSTANCE(GetModuleHandleW(None)?.0);
        let modal = !matches!(kind, "progress" | "drop" | "spare");
        let parent = if modal { from } else { main };
        let style = dialog_style(kind);
        let child = CreateWindowExW(
            if kind == "drop" {
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST
            } else {
                Default::default()
            },
            POPUP,
            TITLE,
            style | WS_CLIPCHILDREN,
            0,
            0,
            w,
            h,
            (!matches!(kind, "drop" | "progress")).then_some(parent),
            None,
            Some(module),
            None,
        )?;
        size_popup(
            child,
            parent,
            w,
            h,
            q["title"].as_str().unwrap_or("Nut Download Manager"),
        )?;
        caption(
            child,
            dark && !kind.starts_with("opt")
                && !matches!(
                    kind,
                    "settings"
                        | "schedule"
                        | "limiter"
                        | "customTools"
                        | "category"
                        | "properties"
                        | "columns"
                        | "pattern"
                        | "export"
                        | "drop"
                ),
        );
        if modal {
            let _ = EnableWindow(parent, false);
        }
        match attach(child, main, env.clone(), tx.clone(), q.clone()) {
            Ok(mut screen) => {
                screen.owner = modal.then_some(parent);
                Ok(screen)
            }
            Err(e) => {
                if modal {
                    let _ = EnableWindow(parent, true);
                }
                let _ = DestroyWindow(child);
                Err(e)
            }
        }
    }
}
fn dismiss(screens: &mut Vec<Screen>, child: HWND) {
    let Some(i) = screens.iter().position(|s| s.h == child) else {
        return;
    };
    if i == 0 {
        return;
    }
    let owner = screens[i].owner;
    drop(screens.remove(i));
    unsafe {
        let _ = DestroyWindow(child);
        if let Some(owner) = owner
            && IsWindowVisible(owner).as_bool()
            && !IsIconic(owner).as_bool()
            && let Some(s) = screens.iter().find(|s| s.h == owner)
        {
            let _ = SetForegroundWindow(owner);
            let _ = s.c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }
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
fn desktop(h: HWND, m: &mut Manager, root: PathBuf, from_browser: bool) -> Result<()> {
    let env = environment(root.join("WebView"))?;
    let (tx, rx) = mpsc::channel::<(HWND, Value)>();
    let mut screens = vec![attach(
        h,
        h,
        env.clone(),
        tx.clone(),
        json!({"kind":"main", "repository":support::has_repository(), "version":env!("CARGO_PKG_VERSION")}),
    )?];
    let mut dark = m.data.settings.dark;
    let (page_tx, page_rx) = mpsc::channel::<Result<Value>>();
    let (test_tx, test_rx) = mpsc::channel::<(usize, Value)>();
    let mut loading = false;
    let mut tray = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: h,
        uID: 1,
        uCallbackMessage: tray::CALLBACK,
        uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE | NIF_SHOWTIP,
        ..Default::default()
    };
    for (a, b) in tray
        .szTip
        .iter_mut()
        .zip("Nut Download Manager".encode_utf16())
    {
        *a = b;
    }
    let slot = browser_slot(&root, h);
    let mut main_hidden = false;
    let mut classic = m.data.settings.display["trayStyle"] == "classic";
    let mut drops = Vec::<String>::new();
    let mut cancelled = config::Cancelled::default();
    let mut current_lang = String::new();
    unsafe {
        let module = HINSTANCE(GetModuleHandleW(None)?.0);
        let mut files_tray = tray::Downloads::new(h, module);
        let icon = |classic| {
            LoadIconW(
                Some(module),
                PCWSTR(if classic { 2usize } else { 1usize } as _),
            )
            .unwrap_or_default()
        };
        tray.hIcon = icon(classic);
        let mut in_tray = tray::install(&mut tray);
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(popup_proc),
            hInstance: module,
            lpszClassName: POPUP,
            hIcon: LoadIconW(Some(module), PCWSTR(1usize as _)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        });
        let _ = PostMessageW(Some(h), COMMAND, WPARAM(0), LPARAM(0));
        caption(h, dark);
        if !from_browser {
            let _ = ShowWindow(h, SW_SHOW);
            let _ = screens[0]
                .c
                .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
        SetTimer(Some(h), 1, 250, None);
        let mut clipboard_seq =
            windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if msg.hwnd == h && msg.message == tray::FILE_EVENT {
                if msg.wParam.0 == 1 {
                    files_tray.restore(None);
                } else {
                    let _ = files_tray.menu(&screens, m);
                }
                continue;
            }
            if msg.hwnd == h && msg.message == WM_APP + 22 {
                files_tray.restart();
            }
            if msg.hwnd == h && msg.message == WM_APP + 22 && in_tray {
                in_tray = tray::install(&mut tray);
                if !in_tray {
                    let _ = ShowWindow(h, SW_RESTORE);
                    let _ = ShowOwnedPopups(h, true);
                }
                continue;
            }
            if msg.hwnd == h && msg.message == tray::EVENT {
                if !in_tray {
                    continue;
                }
                let action = if msg.wParam.0 == 1 {
                    1
                } else {
                    tray::show(h, &m.data.settings.lang, m.data.settings.limiter.enabled)
                        .unwrap_or(1)
                };
                #[cfg(feature = "ui-test")]
                if test_port().is_some() {
                    use std::io::Write;
                    writeln!(
                        OpenOptions::new()
                            .append(true)
                            .open(root.join("verify.log"))?,
                        "Tray event {} action {action}",
                        msg.wParam.0
                    )?;
                }
                if action == 2 {
                    #[cfg(feature = "ui-test")]
                    if test_port().is_some() {
                        use std::io::Write;
                        writeln!(
                            OpenOptions::new()
                                .append(true)
                                .open(root.join("verify.log"))?,
                            "TRAY EXIT"
                        )?;
                    }
                    break;
                }
                if action == 0 {
                    continue;
                }
                if !matches!(action, 6 | 8 | 9 | 11) {
                    let _ = ShowWindow(
                        h,
                        if IsIconic(h).as_bool() {
                            SW_RESTORE
                        } else {
                            SW_SHOW
                        },
                    );
                    let _ = ShowOwnedPopups(h, true);
                    let active = screens
                        .iter()
                        .rev()
                        .find(|s| s.owner.is_some() && s.shown)
                        .unwrap_or(&screens[0]);
                    let _ = SetForegroundWindow(active.h);
                    let _ = active
                        .c
                        .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
                if let Some(cmd) = tray::command(action) {
                    let _ = screens[0].view.PostWebMessageAsJson(&HSTRING::from(
                        json!({"trayCommand":cmd}).to_string(),
                    ));
                }
                continue;
            }
            if msg.hwnd == h && (msg.message == WM_APP + 21 || msg.message == WM_APP + 2) {
                if msg.message == WM_APP + 21
                    || (IsIconic(h).as_bool() && m.data.settings.display["trayIcon"] == true)
                {
                    if !in_tray {
                        in_tray = tray::install(&mut tray);
                    }
                    if in_tray {
                        let _ = ShowOwnedPopups(h, false);
                        let _ = ShowWindow(h, SW_HIDE);
                    } else if msg.message == WM_APP + 21 {
                        let _ = ShowWindow(h, SW_MINIMIZE);
                    }
                } else if main_hidden && IsWindowVisible(h).as_bool() {
                    let _ = ShowOwnedPopups(h, true);
                }
                continue;
            }
            for child in CLOSED.with(|v| v.take()) {
                if let Some(s) = screens.iter().find(|s| s.h == child) {
                    cancelled.observe(s, m);
                }
                files_tray.forget(child);
                dismiss(&mut screens, child);
            }
            let mut restored = false;
            if msg.message == WM_TIMER && msg.hwnd == h {
                receive_browser(&slot);
                let hidden = !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool();
                if hidden != main_hidden {
                    main_hidden = hidden;
                    restored = !hidden;
                    let _ = screens[0].c.SetIsVisible(!hidden);
                    if let Ok(renderer) = screens[0].view.cast::<ICoreWebView2_19>() {
                        let level = if hidden {
                            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                        } else {
                            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                        };
                        let _ = renderer.SetMemoryUsageTargetLevel(level);
                    }
                }
                if restored {
                    let _ = ShowOwnedPopups(h, true);
                }
                let next_classic = m.data.settings.display["trayStyle"] == "classic";
                if classic != next_classic {
                    classic = next_classic;
                    tray.hIcon = icon(classic);
                    in_tray = Shell_NotifyIconW(NIM_MODIFY, &tray).as_bool();
                }
                if !in_tray {
                    in_tray = tray::install(&mut tray);
                }
                if let Some(spare) = screens
                    .iter()
                    .find(|s| {
                        s.params["kind"] == "spare"
                            && (hidden || s.opened.elapsed().as_millis() >= 1500)
                    })
                    .map(|s| s.h)
                {
                    dismiss(&mut screens, spare);
                }
                for screen in &screens {
                    screen.preview.flush(&screen.view);
                }
                for (id, result) in test_rx.try_iter() {
                    if let Some(s) = screens
                        .iter()
                        .find(|s| s.h.0 as usize == id && s.params["kind"] == "network")
                    {
                        let _ = s
                            .view
                            .PostWebMessageAsJson(&HSTRING::from(result.to_string()));
                    }
                }
                if let Some(child) = screens
                    .iter()
                    .find(|s| !s.shown && s.opened.elapsed().as_secs() > 12)
                    .map(|s| s.h)
                {
                    files_tray.forget(child);
                    dismiss(&mut screens, child);
                    let _ = MessageBoxW(
                        Some(h),
                        w!("Could not load the dialog. Please try again."),
                        TITLE,
                        MB_ICONERROR,
                    );
                }
            }
            if msg.hwnd != h || !matches!(msg.message, COMMAND | WM_TIMER) {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
            }
            let mut caller = h;
            let mut reply = Value::Null;
            // The controller creation loop can consume wakeups. The channel owns
            // commands, so always drain backlogs, even after nested message loops.
            let mut drop_window = None;
            if !drops.is_empty() {
                if let Some(batch) = screens
                    .iter()
                    .find(|s| s.params["kind"] == "batch" && s.params["dropBatch"] == true)
                {
                    if batch.shown {
                        let text = drops.join("\n");
                        if batch
                            .view
                            .PostWebMessageAsJson(&HSTRING::from(
                                json!({"dropped":text}).to_string(),
                            ))
                            .is_ok()
                        {
                            drops.clear();
                        }
                        if IsIconic(batch.h).as_bool() {
                            let _ = ShowWindow(batch.h, SW_RESTORE);
                        }
                    }
                } else if IsWindowEnabled(h).as_bool() {
                    let _ = ShowWindow(
                        h,
                        if IsIconic(h).as_bool() {
                            SW_RESTORE
                        } else {
                            SW_SHOW
                        },
                    );
                    let title = if m.data.settings.lang == "fa" {
                        "دانلود گروهی"
                    } else {
                        locale::label(&m.data.settings.lang, "Batch download")
                    };
                    drop_window = Some((
                        h,
                        json!({"op":"window","kind":"batch","dropBatch":true,"title":title,"text":drops.join("\n")}),
                    ));
                    drops.clear();
                }
            }
            if let Some((from, mut q)) = drop_window.or_else(|| rx.try_recv().ok()) {
                let _ = PostMessageW(Some(h), COMMAND, WPARAM(0), LPARAM(0));
                caller = from;
                let Some(index) = screens.iter().position(|s| s.h == from) else {
                    continue;
                };
                if q["op"] == "window" && q["kind"] == "add" && q["prefill"] == true {
                    #[cfg(feature = "ui-test")]
                    let test = test_port().is_some();
                    #[cfg(not(feature = "ui-test"))]
                    let test = false;
                    let links = if test {
                        clipboard_links(
                            "example https://example.invalid/test.zip https://example.invalid/second",
                        )
                    } else {
                        read_links(h).unwrap_or_default()
                    };
                    q["text"] = json!(links.lines().next().unwrap_or_default());
                }
                let op = q["op"].as_str().unwrap_or("");
                match op {
                    #[cfg(feature = "ui-test")]
                    "verify" if test_port().is_some() => {
                        use std::io::Write;
                        let mut log = OpenOptions::new()
                            .append(true)
                            .create(true)
                            .open(root.join("verify.log"))?;
                        writeln!(
                            log,
                            "{} enabled={} {}",
                            screens[index].params["kind"],
                            IsWindowEnabled(h).as_bool(),
                            q["text"]
                        )?;
                        if q["hide"] == true {
                            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                        }
                        if q["restore"] == true {
                            writeln!(
                                log,
                                "tray={in_tray} hidden={}",
                                !IsWindowVisible(h).as_bool()
                            )?;
                            let _ = SendMessageW(
                                h,
                                tray::CALLBACK,
                                Some(WPARAM(0)),
                                Some(LPARAM((NIN_SELECT | (1 << 16)) as isize)),
                            );
                        }
                        if q["trayExit"] == true {
                            ensure!(in_tray, "No tray icon");
                            let _ = SendMessageW(
                                h,
                                tray::CALLBACK,
                                Some(WPARAM(0)),
                                Some(LPARAM((WM_CONTEXTMENU | (1 << 16)) as isize)),
                            );
                        }
                        if q["checkDrop"] == true {
                            ensure!(
                                (GetWindowLongW(from, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0) != 0,
                                "Drop target lost topmost"
                            );
                        }
                        if q["checkFileTray"] == true {
                            ensure!(!IsWindowVisible(from).as_bool(), "Download tray failed");
                            files_tray.restore(Some(from));
                            ensure!(IsWindowVisible(from).as_bool(), "Download restore failed");
                        }
                        if q["checkRestore"] == true {
                            ensure!(
                                in_tray && IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool(),
                                "Tray restore failed"
                            );
                            writeln!(log, "RESTORED")?;
                        }
                        if q["shrink"] == true {
                            SetWindowPos(h, None, 0, 0, 900, 520, SWP_NOMOVE | SWP_NOZORDER)?;
                        }
                        if q["signal"] == true {
                            screens[0].view.PostWebMessageAsJson(&HSTRING::from(
                                json!({"signal":q["text"]}).to_string(),
                            ))?;
                        }
                        if let Some(img) = q["img"]
                            .as_str()
                            .filter(|s| s.chars().all(|c| c.is_ascii_alphanumeric()))
                        {
                            let path = root.join(format!("{img}.png"));
                            let stream = SHCreateStreamOnFileEx(
                                &HSTRING::from(path.as_os_str()),
                                (STGM_CREATE | STGM_WRITE | STGM_SHARE_EXCLUSIVE).0,
                                0,
                                true,
                                None,
                            )?;
                            let cb = webview2_com::CapturePreviewCompletedHandler::create(
                                Box::new(|result| result),
                            );
                            screens[index].view.CapturePreview(
                                COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                                &stream,
                                &cb,
                            )?;
                        }
                        continue;
                    }
                    "painted" => {
                        let s = &mut screens[index];
                        if !s.shown {
                            s.shown = true;
                            #[cfg(feature = "ui-test")]
                            if test_port().is_some() {
                                use std::io::Write;
                                let mut f = OpenOptions::new()
                                    .append(true)
                                    .create(true)
                                    .open(root.join("verify.log"))?;
                                writeln!(
                                    f,
                                    "{} rendering {} ms",
                                    s.params["kind"],
                                    s.opened.elapsed().as_millis()
                                )?;
                            }
                            if s.params["kind"] == "drop" {
                                let _ = SetWindowPos(
                                    from,
                                    Some(HWND_TOPMOST),
                                    0,
                                    0,
                                    0,
                                    0,
                                    SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOACTIVATE,
                                );
                            }
                            if s.params["kind"] == "progress" {
                                if s.params["start"] == "tray" && files_tray.hide(from) {
                                    continue;
                                }
                                if s.params["start"] == "min" {
                                    let _ = ShowWindow(from, SW_SHOWMINNOACTIVE);
                                    continue;
                                }
                            }
                            let _ = ShowWindow(from, SW_SHOW);
                            let _ = SetForegroundWindow(from);
                            let _ = s.c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                        }
                        continue;
                    }
                    "networkTest" if screens[index].params["kind"] == "network" => {
                        let tx = test_tx.clone();
                        let handle = from.0 as usize;
                        let settings = m.data.settings.clone();
                        let job = m.data.jobs.iter().find(|j| j.id == q["job"]).cloned();
                        std::thread::spawn(move || {
                            let data = network::test_link(&settings, job.as_ref(), &q)
                                .unwrap_or_else(|e| json!({"error": format!("{e:#}")}));
                            let _ = tx.send((
                                handle,
                                json!({"networkTest": q["adapter"], "result": data}),
                            ));
                        });
                        continue;
                    }
                    "icons" => {
                        screens[index].preview.icons(&q);
                        continue;
                    }
                    "preview" if from != h => {
                        if m.data.quota.enabled {
                            q["early"] = json!(false);
                        }
                        screens[index].preview.start(&q, &m.data.settings);
                        continue;
                    }
                    "grab" if from == h => {
                        if !loading {
                            let tx = page_tx.clone();
                            let url = q["url"].as_str().unwrap_or_default().to_owned();
                            let route = m.data.settings.proxy.clone();
                            loading = true;
                            std::thread::spawn(move || {
                                let response = grab::read_page(&url, &route)
                                    .map(|html| json!({"ok":"grab","html":html,"url":url}));
                                let _ = tx.send(response);
                            });
                        }
                    }
                    "progressWindow" if screens[index].params["kind"] == "progress" => {
                        match q["action"].as_str() {
                            Some("tray") => {
                                files_tray.hide(from);
                            }
                            Some("min") => {
                                let _ = ShowWindow(from, SW_MINIMIZE);
                            }
                            Some("max") => {
                                let _ = ShowWindow(
                                    from,
                                    if IsZoomed(from).as_bool() {
                                        SW_RESTORE
                                    } else {
                                        SW_MAXIMIZE
                                    },
                                );
                            }
                            _ => {}
                        }
                        continue;
                    }
                    "moveDrop"
                        if screens[index].params["kind"] == "drop"
                            || screens[index].params["kind"] == "progress" =>
                    {
                        let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                        let _ = PostMessageW(
                            Some(from),
                            WM_SYSCOMMAND,
                            WPARAM((SC_MOVE + HTCAPTION) as usize),
                            LPARAM(0),
                        );
                        continue;
                    }
                    "dropped" if screens[index].params["kind"] == "drop" => {
                        let text = clipboard_links(q["text"].as_str().unwrap_or_default());
                        if !text.is_empty() {
                            drops.push(text);
                        }
                        continue;
                    }
                    "warmDialog" if from == h => {
                        // Only pre-load while the user is approaching a dialog button.
                        if !main_hidden
                            && IsWindowEnabled(h).as_bool()
                            && !screens.iter().any(|s| s.params["kind"] == "spare")
                            && let Ok(spare) =
                                popup(h, h, &json!({"kind":"spare"}), &env, &tx, dark)
                        {
                            screens.push(spare);
                        }
                        continue;
                    }
                    "window" if !IsWindowEnabled(from).as_bool() => continue,
                    "window" => {
                        if let Some(s) = screens.iter().skip(1).find(|s| {
                            s.params["kind"] == q["kind"]
                                && s.params["id"] == q["id"]
                                && q["kind"] != "add"
                                && q["kind"] != "batch"
                        }) {
                            files_tray.forget(s.h);
                            let _ = ShowWindow(s.h, SW_RESTORE);
                            let _ = SetForegroundWindow(s.h);
                        } else {
                            let kind = q["kind"].as_str().unwrap_or("");
                            let reuse = from == h
                                && !matches!(kind, "drop" | "progress")
                                && dimensions(kind).is_ok();
                            if reuse
                                && let Some(spare) =
                                    screens.iter_mut().find(|s| s.params["kind"] == "spare")
                            {
                                let (w, height) = dimensions(kind)?;
                                let style = dialog_style(kind) | WS_CLIPCHILDREN;
                                SetWindowLongW(spare.h, GWL_STYLE, style.0 as i32);
                                let _ = SetWindowPos(
                                    spare.h,
                                    None,
                                    0,
                                    0,
                                    0,
                                    0,
                                    SWP_NOMOVE
                                        | SWP_NOSIZE
                                        | SWP_NOZORDER
                                        | SWP_FRAMECHANGED
                                        | SWP_NOACTIVATE,
                                );
                                size_popup(
                                    spare.h,
                                    h,
                                    w,
                                    height,
                                    q["title"].as_str().unwrap_or("Nut"),
                                )?;
                                caption(
                                    spare.h,
                                    dark && !matches!(
                                        kind,
                                        "settings"
                                            | "schedule"
                                            | "limiter"
                                            | "customTools"
                                            | "category"
                                            | "properties"
                                            | "columns"
                                            | "pattern"
                                            | "export"
                                    ),
                                );
                                if kind != "progress" {
                                    spare.owner = Some(h);
                                    let _ = EnableWindow(h, false);
                                }
                                spare.opened = std::time::Instant::now();
                                spare.params = q.clone();
                                caller = spare.h;
                            } else {
                                match popup(h, from, &q, &env, &tx, dark) {
                                    Ok(s) => screens.push(s),
                                    Err(e) => reply = json!({"error":format!("{e:#}")}),
                                }
                            }
                        }
                    }
                    "resize" if from != h => {
                        if q["batch"] == true {
                            screens[index].params["kind"] = json!("batch");
                            caption(from, dark);
                        }
                        let w = q["w"].as_i64().unwrap_or(600).clamp(360, 1200) as i32;
                        let height = q["h"].as_i64().unwrap_or(320).clamp(100, 900) as i32;
                        let _ = size_popup(
                            from,
                            h,
                            w,
                            height,
                            q["title"].as_str().unwrap_or("Nut Download Manager"),
                        );
                    }
                    "close" if from != h => {
                        if q["cancelled"] == true {
                            cancelled.observe(&screens[index], m);
                        }
                        files_tray.forget(from);
                        dismiss(&mut screens, from);
                        continue;
                    }
                    _ => {
                        if op == "init" {
                            screens[index].ready = true;
                            if screens[index].params["kind"] == "spare" {
                                let _ = screens[index]
                                    .view
                                    .PostWebMessageAsJson(w!(r#"{"standby":true}"#));
                                continue;
                            }
                        }
                        reply = execute(m, from, &q)
                            .unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
                        if matches!(
                            reply["ok"].as_str(),
                            Some("toggle" | "pause" | "resume" | "pauseAll" | "add")
                        ) {
                            // Schedule immediately instead of waiting up to 250 ms for the next timer.
                            let _ = PostMessageW(Some(h), WM_TIMER, WPARAM(1), LPARAM(0));
                        }
                        if reply["ok"] == "add"
                            && q["later"] != true
                            && let Some(j) = m.data.jobs.last_mut()
                        {
                            j.prefix = screens[index].preview.prefix.lock().unwrap().take();
                        }
                        if op == "copy" || op == "copyText" {
                            clipboard_seq=windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber();
                        }
                        if dark != m.data.settings.dark {
                            dark = m.data.settings.dark;
                            for s in &screens {
                                caption(
                                    s.h,
                                    dark && !matches!(
                                        s.params["kind"].as_str(),
                                        Some(
                                            "settings"
                                                | "schedule"
                                                | "limiter"
                                                | "customTools"
                                                | "category"
                                                | "properties"
                                                | "columns"
                                                | "pattern"
                                                | "export"
                                        )
                                    ),
                                );
                            }
                        }
                    }
                }
            } else {
                if msg.message != WM_TIMER {
                    continue;
                }
                let seq = windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber();
                if seq != clipboard_seq
                    && m.data.settings.auto_clipboard
                    && let Ok(text) = read_links(h)
                    && !text.is_empty()
                {
                    DRAFTS.lock().unwrap().extend(
                        text.lines()
                            .take(1)
                            .map(|url| json!({"url":url,"clipboard":true}).to_string()),
                    );
                }
                clipboard_seq = seq;
                if let Ok(page) = page_rx.try_recv() {
                    loading = false;
                    reply = page.unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
                }
                let beep = m.data.settings.display["beep"] == true;
                let done_before = if beep {
                    m.data
                        .jobs
                        .iter()
                        .filter(|j| j.state == State::Finished)
                        .count()
                } else {
                    0
                };
                match m.tick() {
                    Ok(false)
                        if !restored && reply.is_null() && DRAFTS.lock().unwrap().is_empty() =>
                    {
                        continue;
                    }
                    Ok(_) => {}
                    Err(e) => reply = json!({"error":format!("{e:#}")}),
                }
                if beep
                    && m.data
                        .jobs
                        .iter()
                        .filter(|j| j.state == State::Finished)
                        .count()
                        > done_before
                {
                    windows_sys::Win32::System::Diagnostics::Debug::MessageBeep(0x40);
                }
            }
            actions::finish(h, m);
            if std::mem::take(&mut m.warn_quota) {
                let _ = screens[0]
                    .view
                    .PostWebMessageAsJson(&HSTRING::from(r#"{"quotaWarning":true}"#));
            }
            if m.exit {
                break;
            }
            for path in m.reveals.drain(..) {
                let _ = reveal(&path, true);
            }
            let lang_changed = current_lang != m.data.settings.lang;
            if lang_changed {
                current_lang.clone_from(&m.data.settings.lang);
            }
            for s in screens
                .iter()
                .filter(|s| s.ready && s.params["kind"] != "spare")
            {
                let category_reply = (reply["ok"] == "categorySave"
                    || reply["ok"] == "optionDone"
                    || reply["ok"] == "networkSave")
                    && screens
                        .iter()
                        .any(|c| c.h == caller && c.owner == Some(s.h));
                // Opening or refreshing an auxiliary dialog doesn't change the library.
                if caller != s.h
                    && !lang_changed
                    && matches!(
                        reply["ok"].as_str(),
                        Some("init" | "networkList" | "configInfo")
                    )
                {
                    continue;
                }
                if caller != s.h
                    && !category_reply
                    && !matches!(
                        s.params["kind"].as_str(),
                        Some("main" | "progress" | "schedule" | "network")
                    )
                {
                    continue;
                }
                let drafts = if s.h == h && IsWindowEnabled(h).as_bool() {
                    {
                        let mut pending = DRAFTS.lock().unwrap();
                        let count = pending.len().min(1);
                        pending.drain(..count).collect::<Vec<_>>()
                    }
                    .iter()
                    .filter_map(|x| draft(x))
                    .filter(|d| m.data.settings.browser || d["browser"] != true)
                    .collect::<Vec<_>>()
                } else {
                    vec![]
                };
                if s.h == h
                    && main_hidden
                    && msg.message == WM_TIMER
                    && !restored
                    && reply.is_null()
                    && drafts.is_empty()
                    && !lang_changed
                {
                    continue;
                }
                // Serialize directly from borrowed data, without cloning the
                // dictionary, library or intermediate JSON strings for each update.
                let jobs = if s.params["kind"] == "progress" {
                    m.data
                        .jobs
                        .iter()
                        .find(|j| j.id == s.params["id"])
                        .map_or(&[][..], std::slice::from_ref)
                } else {
                    &m.data.jobs
                };
                let initial = lang_changed || !s.shown || (caller == s.h && reply["ok"] == "init");
                let text = serde_json::to_string(&WindowMessage {
                    reply: if caller == s.h || category_reply {
                        &reply
                    } else {
                        &Value::Null
                    },
                    params: &s.params,
                    drafts: &drafts,
                    dictionary: initial.then(|| locale::dictionary(&current_lang)),
                    library: WindowLibrary {
                        jobs,
                        settings: &m.data.settings,
                        quota: &m.data.quota,
                        queues: &m.data.queues,
                    },
                })?;
                let _ = s.view.PostWebMessageAsJson(&HSTRING::from(text));
            }
        }
        if in_tray {
            let _ = Shell_NotifyIconW(NIM_DELETE, &tray);
        }
        screens.clear();
        let _ = DestroyWindow(h);
    }
    Ok(())
}
