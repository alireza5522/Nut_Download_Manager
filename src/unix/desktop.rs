use super::*;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::{Duration, Instant};

unsafe extern "C" {
    fn nut_init(icon: *const u8, size: usize) -> c_int;
    fn nut_tray(icon: *const u8, size: usize);
    fn nut_loop();
    fn nut_window(
        id: WindowId,
        parent: WindowId,
        kind: *const c_char,
        title: *const c_char,
        w: c_int,
        h: c_int,
        html: *const c_char,
    );
    fn nut_script(id: WindowId, script: *const c_char);
    fn nut_action(
        id: WindowId,
        op: *const c_char,
        title: *const c_char,
        w: c_int,
        h: c_int,
    ) -> c_int;
}

pub struct Screen {
    h: WindowId,
    parent: WindowId,
    pub params: Value,
    ready: bool,
    preview: preview::Session,
}
impl Screen {
    fn new(h: WindowId, parent: WindowId, params: Value) -> Result<Self> {
        let kind = params["kind"].as_str().context("Missing window kind")?;
        let (w, height) = if h == 1 {
            (1174, 525)
        } else {
            dimensions(kind)?
        };
        let title = CString::new(params["title"].as_str().unwrap_or("Nut Download Manager"))?;
        let html = if h == 1 {
            include_str!(concat!(env!("OUT_DIR"), "/main.html"))
        } else {
            include_str!(concat!(env!("OUT_DIR"), "/nut.html"))
        };
        #[cfg(feature = "ui-test")]
        let html = if std::env::var_os("NUT_SMOKE").is_some() {
            html.replace(
                "</body>",
                concat!(
                    "<script>",
                    include_str!("../../tests/webkit-smoke.js"),
                    "</script></body>"
                ),
            )
        } else {
            html.to_owned()
        };
        unsafe {
            nut_window(
                h,
                parent,
                CString::new(kind)?.as_ptr(),
                title.as_ptr(),
                w,
                height,
                CString::new(html)?.as_ptr(),
            )
        }
        Ok(Self {
            h,
            parent,
            params,
            ready: false,
            preview: Default::default(),
        })
    }
}
fn action(h: WindowId, op: &str) -> bool {
    unsafe { nut_action(h, CString::new(op).unwrap().as_ptr(), c"".as_ptr(), 0, 0) != 0 }
}
fn send(h: WindowId, value: impl serde::Serialize) {
    // Double encode JSON to avoid evaluating object literals or interpolating user input.
    if let Ok(data) = serde_json::to_string(&value) {
        let mut script = Vec::with_capacity(data.len() + data.len() / 4 + 64);
        script.extend_from_slice(b"window.nutReceive?.(JSON.parse(");
        if serde_json::to_writer(&mut script, &data).is_err() {
            return;
        }
        script.extend_from_slice(b"))");
        if let Ok(script) = CString::new(script) {
            unsafe { nut_script(h, script.as_ptr()) }
        }
    }
}
// A native host normally writes the request and exits before the next UI tick.
// Read queued bytes without changing socket options on an already closed peer.
struct LinkReader {
    stream: UnixStream,
    data: Vec<u8>,
    opened: Instant,
}
impl LinkReader {
    fn new(stream: UnixStream) -> Self {
        Self {
            stream,
            data: Vec::new(),
            opened: Instant::now(),
        }
    }

    fn receive(&mut self) -> std::io::Result<Option<&str>> {
        use std::io::{Error, ErrorKind};
        use std::os::fd::AsRawFd;
        let mut buf = [0u8; 4096];
        loop {
            // SAFETY: stream owns the fd and buf is writable for exactly buf.len() bytes.
            let n = unsafe {
                libc::recv(
                    self.stream.as_raw_fd(),
                    buf.as_mut_ptr().cast(),
                    buf.len(),
                    libc::MSG_DONTWAIT,
                )
            };
            if n < 0 {
                let err = Error::last_os_error();
                match err.kind() {
                    ErrorKind::WouldBlock if self.opened.elapsed() < Duration::from_secs(2) => {
                        return Ok(None);
                    }
                    ErrorKind::Interrupted => continue,
                    _ => return Err(err),
                }
            }
            if n == 0 {
                return std::str::from_utf8(&self.data)
                    .map(Some)
                    .map_err(|_| ErrorKind::InvalidData.into());
            }
            if self.data.len() + n as usize > 30000 {
                return Err(ErrorKind::InvalidData.into());
            }
            self.data.extend_from_slice(&buf[..n as usize]);
        }
    }
}

struct Desktop {
    manager: Manager,
    screens: Vec<Screen>,
    next: WindowId,
    main_painted: bool,
    incoming: UnixListener,
    readers: Vec<LinkReader>,
    pending: VecDeque<Value>,
    cancelled: config::Cancelled,
    tests: mpsc::Receiver<(WindowId, Value)>,
    results: mpsc::Sender<(WindowId, Value)>,
    classic: bool,
    last_tick: Instant,
    last_clipboard: Instant,
    clipboard: String,
    language: String,
}
impl Desktop {
    fn present(&mut self, parent: WindowId, q: Value) -> Result<()> {
        let kind = q["kind"].as_str().context("Window")?;
        if kind == "progress"
            && !self
                .manager
                .data
                .jobs
                .iter()
                .any(|j| j.id == q["id"] && j.state != State::Finished)
        {
            return Ok(());
        }
        if let Some(s) = self.screens.iter().skip(1).find(|s| {
            s.params["kind"] == kind
                && s.params["id"] == q["id"]
                && !matches!(kind, "batch" | "add")
        }) {
            action(s.h, "show");
        } else {
            self.next += 1;
            let modal = !matches!(kind, "drop" | "progress" | "complete");
            self.screens
                .push(Screen::new(self.next, if modal { parent } else { 0 }, q)?);
        }
        Ok(())
    }
    fn update(&mut self, h: WindowId, reply: Value) {
        let classic = self.manager.data.settings.display["trayStyle"] == "classic";
        if classic != self.classic {
            self.classic = classic;
            let icon: &[u8] = if classic {
                include_bytes!(concat!(env!("OUT_DIR"), "/classic.ico"))
            } else {
                include_bytes!("../../browser/extension/nut-128.png")
            };
            unsafe { nut_tray(icon.as_ptr(), icon.len()) };
        }
        let lang = &self.manager.data.settings.lang;
        let switched = self.language != *lang;
        if switched {
            self.language.clone_from(lang)
        }
        let parent = self
            .screens
            .iter()
            .find(|s| s.h == h)
            .map_or(0, |s| s.parent);
        let modal = self.screens.iter().any(|s| s.parent == 1);
        let d = &self.manager.data;
        for s in self.screens.iter().filter(|s| s.ready) {
            let owner = parent == s.h
                && matches!(
                    reply["ok"].as_str(),
                    Some("categorySave" | "optionDone" | "networkSave")
                );
            let caller = h == s.h || owner;
            if !caller
                && !switched
                && (!matches!(
                    s.params["kind"].as_str(),
                    Some("main" | "progress" | "network" | "schedule")
                ) || matches!(
                    reply["ok"].as_str(),
                    Some("init" | "configInfo" | "networkList" | "guideImage")
                ) || !action(s.h, "visible"))
            {
                continue;
            }
            let initial = switched || (caller && reply["ok"] == "init");
            let drafts = if s.h == 1 && !modal {
                self.pending.pop_front()
            } else {
                None
            };
            let jobs = if matches!(s.params["kind"].as_str(), Some("progress" | "complete")) {
                d.jobs
                    .iter()
                    .find(|j| s.params["id"] == j.id)
                    .map_or(&[][..], std::slice::from_ref)
            } else {
                &d.jobs
            };
            send(
                s.h,
                WindowMessage {
                    library: WindowLibrary {
                        jobs,
                        settings: &d.settings,
                        quota: &d.quota,
                        queues: &d.queues,
                    },
                    params: &s.params,
                    reply: if caller { &reply } else { &Value::Null },
                    dictionary: initial.then(|| locale::dictionary(lang)),
                    drafts: drafts.as_slice(),
                },
            );
        }
    }
    fn command(&mut self, h: WindowId, mut q: Value) -> Result<()> {
        let Some(i) = self.screens.iter().position(|s| s.h == h) else {
            return Ok(());
        };
        let op = q["op"].as_str().context("Missing command")?;
        match op {
            "init" => {
                self.screens[i].ready = true;
                self.update(h, json!({"ok":"init"}));
            }
            "painted" => {
                self.main_painted |= h == 1;
                #[cfg(feature = "ui-test")]
                if std::env::var_os("NUT_SMOKE").is_some() {
                    eprintln!("WebKit painted {}", self.screens[i].params["kind"]);
                    if h == 1 {
                        fs::write(profile::root()?.join("ui-ready"), b"")?;
                    }
                }
                let params = &self.screens[i].params;
                if params["kind"] == "progress"
                    && matches!(params["start"].as_str(), Some("min" | "tray"))
                {
                    action(h, "min");
                } else {
                    action(h, "show");
                }
            }
            "restored" => self.update(h, Value::Null),
            "window" => {
                if q["kind"] == "add" && q["prefill"] == true {
                    q["text"] = json!(
                        read_links(h)
                            .unwrap_or_default()
                            .lines()
                            .next()
                            .unwrap_or_default()
                    );
                }
                self.present(h, q)?
            }
            "close" if h == 1 => {
                action(h, "hide");
            }
            "close" => {
                if q["cancelled"] == true {
                    self.cancelled.observe(&self.screens[i], &mut self.manager)
                }
                if self.screens.iter().any(|s| s.parent == h) {
                    return Ok(());
                }
                self.screens.remove(i);
                action(h, "close");
                self.update(0, Value::Null);
            }
            "resize" if h != 1 => {
                if q["batch"] == true {
                    self.screens[i].params["kind"] = json!("batch")
                }
                let title = CString::new(q["title"].as_str().unwrap_or("Nut Download Manager"))?;
                let w = q["w"].as_i64().unwrap_or(600).clamp(360, 1200) as i32;
                let height = q["h"].as_i64().unwrap_or(320).clamp(100, 900) as i32;
                unsafe {
                    nut_action(h, c"resize".as_ptr(), title.as_ptr(), w, height);
                }
            }
            "tray" => {
                action(1, "show");
                self.update(1, Value::Null);
                if let Some(cmd) = q["command"].as_str() {
                    send(1, json!({"trayCommand":cmd}))
                }
            }
            "progressWindow" => {
                if let Some(op @ ("tray" | "min" | "max")) = q["action"].as_str() {
                    action(h, op);
                }
            }
            "moveDrop" => {
                action(h, "move");
            }
            "dropped" => {
                let text = clipboard_links(q["text"].as_str().unwrap_or_default());
                if !text.is_empty() {
                    if let Some(screen) =
                        self.screens.iter().find(|s| s.params["dropBatch"] == true)
                    {
                        send(screen.h, json!({"dropped":text}))
                    } else {
                        self.present(1,json!({"kind":"batch","title":"Batch download","dropBatch":true,"text":text}))?
                    }
                }
            }
            "networkTest" => {
                let tx = self.results.clone();
                let settings = self.manager.data.settings.clone();
                let job = self
                    .manager
                    .data
                    .jobs
                    .iter()
                    .find(|j| j.id == q["job"])
                    .cloned();
                std::thread::spawn(move || {
                    let data = network::test_link(&settings, job.as_ref(), &q)
                        .unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
                    let _ = tx.send((h, json!({"networkTest":q["adapter"],"result":data})));
                });
            }
            "preview" => {
                if self.manager.data.quota.enabled {
                    q["early"] = json!(false)
                }
                self.screens[i]
                    .preview
                    .start(&q, &self.manager.data.settings);
            }
            "icons" => {
                let mut icons = Vec::new();
                if let Some(keys) = q["keys"].as_array() {
                    for key in keys.iter().take(500).filter_map(Value::as_str) {
                        if let Some((size @ ("16" | "32"), ext)) = key.split_once('.')
                            && ext.len() <= 24
                            && ext.bytes().all(|c| c.is_ascii_alphanumeric())
                            && let Some(data) =
                                dialog(h, if size == "16" { "icon16" } else { "icon32" }, ext)
                        {
                            icons.push(json!({"icon":key,"png":data}));
                        }
                    }
                }
                if !icons.is_empty() {
                    send(h, json!({"previews":icons}));
                }
            }
            "warmDialog" => {} // Create native WebKit windows only on demand.
            #[cfg(feature = "ui-test")]
            "smoke" if std::env::var_os("NUT_SMOKE").is_some() => {
                println!("NUT-SMOKE {}", q["result"]);
                self.manager.exit = true;
            }
            _ => {
                let reply = execute(&mut self.manager, h, &q)?;
                if op == "add"
                    && q["later"] != true
                    && let Some(j) = self.manager.data.jobs.last_mut()
                {
                    j.prefix = self.screens[i].preview.prefix.lock().unwrap().take();
                }
                if matches!(op, "copy" | "copyText") {
                    self.clipboard = read_links(h).unwrap_or_default()
                }
                if matches!(
                    op,
                    "add" | "toggle" | "pause" | "resume" | "again" | "pauseAll"
                ) {
                    self.manager.tick()?;
                }
                self.update(h, reply);
            }
        }
        Ok(())
    }
    fn receive_links(&mut self) {
        while self.readers.len() < 8 {
            let Ok((stream, _)) = self.incoming.accept() else {
                break;
            };
            self.readers.push(LinkReader::new(stream));
        }
        let mut activate = false;
        self.readers.retain_mut(|reader| {
            let raw = match reader.receive() {
                Ok(None) => return true,
                Ok(Some(data)) => data,
                Err(err) => {
                    eprintln!("Discarding incomplete desktop request: {err}");
                    return false;
                }
            };
            if let Some(value) = draft(raw)
                && self.pending.len() < 100
                && (value["browser"] != true || self.manager.data.settings.browser)
            {
                #[cfg(feature = "ui-test")]
                eprintln!("Accepted desktop link");
                self.pending.push_back(value);
            }
            activate = true;
            false
        });
        if activate {
            action(1, "show");
            self.update(1, Value::Null);
        }
    }
    fn pulse(&mut self) -> Result<()> {
        for (h, q) in EVENTS.with(|v| v.take()) {
            if let Err(e) = self.command(h, q) {
                self.update(h, json!({"error":format!("{e:#}")}))
            }
        }
        if self.manager.exit {
            return Ok(());
        }
        for (h, q) in self.tests.try_iter() {
            send(h, q)
        }
        for s in &self.screens {
            let previews = s.preview.responses();
            if !previews.is_empty() {
                send(s.h, json!({"previews":previews}))
            }
        }
        if self.last_tick.elapsed() < Duration::from_millis(225) {
            return Ok(());
        }
        self.last_tick = Instant::now();
        if self.main_painted {
            self.receive_links();
        }
        if self.manager.data.settings.auto_clipboard
            && self.last_clipboard.elapsed() >= Duration::from_millis(900)
        {
            self.last_clipboard = Instant::now();
            let text = read_links(1).unwrap_or_default();
            if self.clipboard != text {
                self.clipboard = text;
                if let Some(url) = self.clipboard.lines().next()
                    && self.pending.len() < 100
                {
                    self.pending.push_back(json!({"url":url,"clipboard":true}));
                    self.update(1, Value::Null);
                }
            }
        }
        let changed = self.manager.tick()?;
        let finished = completion_windows(&self.manager);
        if !finished.is_empty() && self.manager.data.settings.display["beep"] == true {
            action(1, "beep");
        }
        for (id, dialog) in finished {
            if let Some(i) = self
                .screens
                .iter()
                .position(|s| s.params["kind"] == "progress" && s.params["id"] == id)
            {
                let old = self.screens.remove(i);
                action(old.h, "close");
            }
            if let Some(params) = dialog
                && let Err(e) = self.present(1, params)
            {
                alert(&format!("{e:#}"));
            }
        }
        if let Err(e) = finish(&mut self.manager) {
            alert(&format!("{e:#}"));
        }
        if std::mem::take(&mut self.manager.warn_quota) {
            send(1, json!({"quotaWarning":true}))
        }
        if changed || (!self.pending.is_empty() && !self.screens.iter().any(|s| s.parent == 1)) {
            self.update(0, Value::Null)
        }
        Ok(())
    }
}
thread_local! {
    static DESKTOP:RefCell<Option<Desktop>>=const{RefCell::new(None)};
    static EVENTS:RefCell<Vec<(WindowId,Value)>>=const{RefCell::new(Vec::new())};
}
// Both shells dispatch only on the GUI thread. Native dialogs may run nested event loops.
#[unsafe(no_mangle)]
unsafe extern "C" fn nut_post(id: WindowId, text: *const c_char) {
    if !text.is_null()
        && let Ok(q) = serde_json::from_slice(unsafe { CStr::from_ptr(text) }.to_bytes())
    {
        EVENTS.with(|v| v.borrow_mut().push((id, q)));
    }
}
#[unsafe(no_mangle)]
extern "C" fn nut_tick() -> c_int {
    DESKTOP.with(|v| {
        let Ok(mut guard) = v.try_borrow_mut() else {
            return 1;
        };
        let Some(app) = guard.as_mut() else { return 1 };
        if let Err(e) = app.pulse() {
            alert(&format!("{e:#}"));
            app.manager.exit = true;
        }
        (!app.manager.exit).into()
    })
}

pub fn run() -> Result<()> {
    let root = profile::root()?;
    fs::create_dir_all(&root)?;
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700))?;
    let mut raw = std::env::args().nth(1).unwrap_or_default();
    if raw == "--browser-stdin" {
        raw.clear();
        std::io::stdin().take(30001).read_to_string(&mut raw)?;
        ensure!(
            raw.len() <= 30000 && draft(&raw).is_some(),
            "Invalid browser request"
        );
    }
    let socket = root.join("app.sock");
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join("app.lock"))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => {
            for _ in 0..40 {
                if let Ok(mut stream) = UnixStream::connect(&socket) {
                    stream.write_all(raw.as_bytes())?;
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            anyhow::bail!("Another Nut instance is starting");
        }
        Err(e) => return Err(e.into()),
    }
    if socket.try_exists()? {
        fs::remove_file(&socket)?
    }
    let incoming = UnixListener::bind(&socket)?;
    incoming.set_nonblocking(true)?;
    #[cfg(target_os = "linux")]
    let system_folder = Command::new("xdg-user-dir")
        .arg("DOWNLOAD")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
        .filter(|p| p.is_absolute())
        .unwrap_or(profile::home()?.join("Downloads"));
    #[cfg(target_os = "macos")]
    let system_folder = profile::home()?.join("Downloads");
    let folder = if cfg!(feature = "ui-test") {
        root.join("files")
    } else {
        system_folder
    };
    let manager = Manager::load(root, folder)?;
    let settings = &manager.data.settings;
    manager.publish_browser(&settings.display["options"], &settings.extensions)?;
    let incoming_link = draft(&raw).filter(|v| v["browser"] != true || settings.browser);
    let icon = include_bytes!("../../browser/extension/nut-128.png");
    ensure!(
        unsafe { nut_init(icon.as_ptr(), icon.len()) } != 0,
        "Unable to open the desktop display"
    );
    let params = json!({"kind":"main","repository":support::has_repository(),"version":env!("CARGO_PKG_VERSION"),"platform":format!("{} {} · Rust · WebKit",std::env::consts::OS,std::env::consts::ARCH)});
    let initial_clipboard = if settings.auto_clipboard {
        read_links(1).unwrap_or_default()
    } else {
        String::new()
    };
    let main = Screen::new(1, 0, params)?;
    let (results, tests) = mpsc::channel();
    let desktop = Desktop {
        manager,
        screens: vec![main],
        next: 1,
        main_painted: false,
        incoming,
        readers: Vec::new(),
        pending: incoming_link.into_iter().collect(),
        cancelled: Default::default(),
        tests,
        results,
        classic: false,
        last_tick: Instant::now(),
        last_clipboard: Instant::now(),
        clipboard: initial_clipboard,
        language: String::new(),
    };
    DESKTOP.with(|v| v.replace(Some(desktop)));
    unsafe { nut_loop() }
    let mut app = DESKTOP.with(|v| v.take()).unwrap();
    let _ = fs::remove_file(socket);
    app.manager.shutdown()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_after_sender_exit() {
        let (mut client, socket) = UnixStream::pair().unwrap();
        let data = "https://example.org/file.zip".to_owned();
        client.write_all(data.as_bytes()).unwrap();
        drop(client);
        assert_eq!(
            LinkReader::new(socket).receive().unwrap(),
            Some(data.as_str())
        );
    }

    #[test]
    fn fragmented_utf8_request_never_blocks_the_ui() {
        let (mut client, socket) = UnixStream::pair().unwrap();
        let mut reader = LinkReader::new(socket);
        assert_eq!(reader.receive().unwrap(), None);
        client.write_all(&[0xc3]).unwrap();
        assert_eq!(reader.receive().unwrap(), None);
        client.write_all(&[0xa9]).unwrap();
        drop(client);
        assert_eq!(reader.receive().unwrap(), Some("é"));
    }

    #[test]
    fn reject_oversized_request() {
        let (mut client, socket) = UnixStream::pair().unwrap();
        let mut reader = LinkReader::new(socket);
        for _ in 0..30 {
            client.write_all(&[b'x'; 1000]).unwrap();
            assert_eq!(reader.receive().unwrap(), None);
        }
        client.write_all(b"x").unwrap();
        drop(client);
        assert_eq!(
            reader.receive().unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
    }
}
