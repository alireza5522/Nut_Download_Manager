use crate::{
    http::Url,
    transfer::{self, Limit, Progress},
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering::Relaxed},
    thread,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn uid() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .to_string()
}
pub fn save_json(path: &Path, data: &impl Serialize) -> Result<()> {
    let tmp = path.with_extension("tmp");
    // serde_json emits many small writes for a long history. Batch system calls
    // while keeping the on-disk checkpoint atomic and independent of file size.
    let mut f = std::io::BufWriter::with_capacity(32 * 1024, File::create(&tmp)?);
    serde_json::to_writer(&mut f, data)?;
    f.flush()?;
    f.get_ref().sync_all()?;
    drop(f);
    fs::rename(tmp, path)?;
    Ok(())
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(a), Some(c)) = (
                (b[i + 1] as char).to_digit(16),
                (b[i + 2] as char).to_digit(16),
            )
        {
            out.push((16 * a + c) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn safe_name(s: &str) -> String {
    sanitize(&s.chars().take(120).collect::<String>())
}
fn sanitize(s: &str) -> String {
    let mut name: String = s
        .chars()
        .map(|c| {
            if c.is_control()
                || "<>:\"/\\|?*".contains(c)
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    name = name.trim_matches([' ', '.']).to_string();
    if name.is_empty() {
        return "download.bin".into();
    }
    let stem = name.split('.').next().unwrap().trim_end().to_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "NUL" | "AUX" | "CONIN$" | "CONOUT$"
    ) || ((stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.chars().count() == 4
        && "0123456789¹²³".contains(stem.chars().last().unwrap()))
    {
        name.insert(0, '_');
    }
    name
}

pub fn from_disposition(value: &str) -> Option<String> {
    let mut basic = None;
    for field in value.split(';').skip(1) {
        let Some((key, val)) = field.trim().split_once('=') else {
            continue;
        };
        let val = val.trim().trim_matches('"');
        if val.is_empty() {
            continue;
        }
        if key.trim().eq_ignore_ascii_case("filename*") {
            let mut pieces = val.splitn(3, '\'');
            if pieces.next()?.eq_ignore_ascii_case("utf-8")
                && let Some(s) = pieces.nth(1)
                && !s.is_empty()
            {
                return Some(safe_name(&decode(s)));
            }
        } else if key.trim().eq_ignore_ascii_case("filename") {
            basic = Some(safe_name(val));
        }
    }
    basic
}

pub fn suggested(url: &str) -> String {
    let base = url.split(['?', '#']).next().unwrap();
    let path = base
        .split_once("://")
        .and_then(|(_, host)| host.split_once('/'))
        .map(|(_, p)| p)
        .unwrap_or("");
    safe_name(&decode(path.rsplit('/').next().unwrap()))
}

pub fn category(name: &str) -> &'static str {
    match name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "zip" | "7z" | "rar" | "gz" | "xz" | "bz2" | "tar" | "iso" | "zst" | "tgz" => "archive",
        "pdf" | "docx" | "doc" | "odt" | "txt" | "rtf" | "epub" | "xlsx" | "pptx" | "csv"
        | "xls" | "ppt" | "md" => "document",
        "mp3" | "aac" | "flac" | "m4a" | "ogg" | "opus" | "wav" | "wma" => "music",
        "mp4" | "avi" | "webm" | "mkv" | "mov" | "wmv" | "m4v" | "ts" | "flv" => "video",
        "exe" | "msi" | "msix" | "apk" | "dmg" | "deb" | "rpm" => "program",
        "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp" | "avif" | "svg" | "heic" => "image",
        _ => "other",
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Waiting,
    Queued,
    Running,
    Paused,
    Failed,
    Finished,
}
use crate::{proxy::Proxy, queue::Queue};
use State::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Job {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<crate::network::Config>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub network_stats: crate::network::Stats,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub network_lanes: Vec<String>,
    pub id: String,
    pub queue: String,
    pub tried: u64,
    pub proxy: Option<Proxy>,
    #[serde(skip)]
    pub auth: Option<(String, String)>,
    #[serde(skip)]
    pub prefix: Option<crate::preview::Prefix>,
    #[serde(skip)]
    pub config: serde_json::Value,
    #[serde(default)]
    pub temp_root: Option<PathBuf>,
    #[serde(default)]
    pub overwrite: bool,
    #[serde(default)]
    pub parts: Vec<u64>,
    #[serde(default)]
    pub limit: u64,
    #[serde(default)]
    pub temporary_limit: bool,
    #[serde(default)]
    pub completion: crate::queue::Completion,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub recheck: bool,
    #[serde(default)]
    pub reveal: bool,
    #[serde(default)]
    pub auto_name: bool,
    pub url: String,
    #[serde(default)]
    pub referer: String,
    #[serde(default)]
    pub send_referer: bool,
    #[serde(default)]
    pub parent: String,
    pub name: String,
    pub folder: PathBuf,
    pub category: String,
    pub description: String,
    pub state: State,
    pub added: u64,
    pub done: u64,
    pub total: Option<u64>,
    pub resume: bool,
    pub error: String,
    #[serde(default)]
    pub rate: u64,
    #[serde(default)]
    pub lanes: u64,
    #[serde(default)]
    pub retry: u64,
    #[serde(default)]
    pub phase: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SpeedLimiter {
    pub enabled: bool,
    pub startup: bool,
    pub kib: u64,
}
impl Default for SpeedLimiter {
    fn default() -> Self {
        Self {
            enabled: false,
            startup: false,
            kib: 10,
        }
    }
}
impl SpeedLimiter {
    fn effective(&self, local: u64) -> u64 {
        if !self.enabled {
            local
        } else if local == 0 {
            self.kib
        } else {
            local.min(self.kib)
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub network: crate::network::Config,
    #[serde(default)]
    pub limiter: SpeedLimiter,
    pub proxy: Proxy,
    pub progress: bool,
    pub categories: bool,
    pub auto_clipboard: bool,
    pub browser: bool,
    pub extensions: String,
    pub display: serde_json::Value,
    pub folder: PathBuf,
    pub parallel: usize,
    pub connections: u64,
    pub limit: u64,
    pub lang: String,
    pub dark: bool,
}
impl Settings {
    pub fn validate(&self) -> Result<()> {
        self.proxy.validate()?;
        self.network.validate()?;
        ensure!(
            self.folder.is_absolute()
                && (1..=6).contains(&self.parallel)
                && (1..=32).contains(&self.connections)
                && (1..=1_000_000).contains(&self.limiter.kib)
                && self.limit <= 1_000_000
                && crate::locale::LANGUAGES.get(&self.lang).is_some(),
            "Invalid settings"
        );
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
pub struct Library {
    #[serde(default)]
    pub quota: crate::quota::Quota,
    pub jobs: Vec<Job>,
    pub settings: Settings,
    pub queues: Vec<Queue>,
}
impl Library {
    fn new(folder: PathBuf) -> Self {
        Self {
            quota: Default::default(),
            jobs: vec![],
            settings: Settings {
                network: Default::default(),
                limiter: SpeedLimiter::default(),
                proxy: Proxy::default(),
                progress: true,
                categories: true,
                browser: true,
                auto_clipboard: false,
                extensions: "3GP 7Z AAC ACE AIF APK ARJ ASF AVI BIN BZ2 EXE GZ GZIP IMG ISO LZH M4A M4V MKV MOV MP3 MP4 MPA MPE MPEG MPG MSI MSU OGG OGV PDF PLJ PPS PPT QT R0* R1* RA RAR RM RMVB SEA SIT SITX TAR TIF TIFF WAV WMA WMV Z ZIP"
                    .into(),
                display: serde_json::json!({}),
                folder,
                parallel: 2,
                connections: 8,
                limit: 0,
                lang: "en".into(),
                dark: true,
            },
            queues: vec![Queue::default()],
        }
    }
}
#[derive(Deserialize)]
pub struct Batch {
    pub urls: String,
    pub folder: PathBuf,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub later: bool,
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Overrides {
    pub network: Option<crate::network::Config>,
    pub parent: String,
    pub referers: HashMap<String, String>,
    pub queue: String,
    pub proxy: Option<Proxy>,
    pub login: String,
    pub password: String,
    pub destinations: Vec<Destination>,
    pub remember: bool,
    pub overwrite: bool,
}
#[derive(Deserialize)]
pub struct Destination {
    #[serde(default)]
    pub size: Option<u64>,
    pub name: String,
    pub folder: PathBuf,
    pub category: String,
}

struct Worker {
    live: Arc<Progress>,
    thread: thread::JoinHandle<Result<PathBuf>>,
    sample: Instant,
    prev: u64,
    last_data: Instant,
    after: Option<State>,
}
pub enum CompletionSource {
    Download(String),
    Queue(String),
}
impl CompletionSource {
    pub fn file<'a>(&self, jobs: &'a [Job]) -> Option<&'a Job> {
        match self {
            Self::Download(id) => jobs.iter().find(|job| job.id == *id),
            Self::Queue(_) => None,
        }
    }
    pub fn label(&self) -> &str {
        match self {
            Self::Download(id) | Self::Queue(id) => id,
        }
    }
}

pub struct Manager {
    pub data: Library,
    root: PathBuf,
    limit: Arc<Limit>,
    workers: HashMap<String, Worker>,
    last_save: Instant,
    dirty: bool,
    closing: bool,
    pub reveals: Vec<PathBuf>,
    pub exit: bool,
    pub completed: Vec<(CompletionSource, crate::queue::Completion)>,
    pub warn_quota: bool,
}

impl Manager {
    pub fn load(root: PathBuf, folder: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        let db = root.join("downloads.json");
        let mut data: Library = if db.try_exists()? {
            serde_json::from_slice(&fs::read(&db)?).context("Cannot read downloads.json")?
        } else {
            Library::new(folder)
        };
        data.settings.validate()?;
        data.settings.limiter.enabled = data.settings.limiter.startup;
        if !data.queues.iter().any(|q| q.id == "sync") {
            data.queues.push(Queue {
                id: "sync".into(),
                name: "Synchronization queue".into(),
                enabled: false,
                ..Default::default()
            });
        }
        // Restore the sidebar once for profiles affected by older UI builds.
        if data.settings.display["sidebarRestored"] != true {
            data.settings.categories = true;
            data.settings.display["sidebarRestored"] = serde_json::json!(true);
        }
        ensure!(
            data.queues.iter().any(|q| q.id == "main"),
            "Missing main queue"
        );
        for q in &mut data.queues {
            q.validate()?;
            if q.startup {
                q.enabled = true;
            }
        }
        for j in &mut data.jobs {
            ensure!(
                !j.id.is_empty()
                    && j.id.bytes().all(|c| c.is_ascii_digit())
                    && sanitize(&j.name) == j.name
                    && j.folder.is_absolute()
                    && j.temp_root.as_ref().is_none_or(|d| d.is_absolute()),
                "Invalid stored download"
            );
            if j.temporary_limit {
                j.limit = 0;
            }
            if j.state == Finished
                && j.queue == "sync"
                && data.queues.iter().any(|q| q.id == j.queue && q.startup)
            {
                j.recheck = true;
                j.state = Queued;
            }
            if j.state == Running
                || (j.state == Waiting && data.queues.iter().any(|q| q.id == j.queue && q.startup))
            {
                j.state = Queued;
            }
            j.rate = 0;
            j.lanes = 0;
            j.phase.clear();
        }
        let limit = Arc::new(Limit::default());
        data.quota.validate()?;
        data.quota.advance(now());
        *limit.quota.lock().unwrap() = data.quota.clone();
        limit.set(data.settings.limit);
        limit.networks.update(&data.settings.network);
        Ok(Self {
            data,
            root,
            limit,
            workers: HashMap::new(),
            last_save: Instant::now(),
            dirty: true,
            closing: false,
            reveals: vec![],
            exit: false,
            completed: vec![],
            warn_quota: false,
        })
    }
    pub fn save(&mut self) -> Result<()> {
        save_json(&self.root.join("downloads.json"), &self.data)?;
        self.dirty = false;
        self.last_save = Instant::now();
        Ok(())
    }
    // Publish only preferences needed by the optional extension, never local
    // paths, the download library, account names or protected secrets.
    pub fn publish_browser(&self, c: &serde_json::Value, extensions: &str) -> Result<()> {
        let enabled = |name: &str| {
            c["browsers"]
                .as_array()
                .and_then(|a| a.iter().find(|r| r["name"] == name))
                .map_or(self.data.settings.browser, |r| r["on"] == true)
        };
        let options = serde_json::json!({
            "chrome": enabled("Google Chrome"), "edge":enabled("Microsoft Edge"),
            "firefox": enabled("Mozilla Firefox"), "opera": enabled("Opera"),
            "brave": enabled("Brave"), "vivaldi": enabled("Vivaldi"),
            "browserProxy":c["browserProxy"],
            "keys":c["keys"],"menu":c["menu"],"panels":c["panels"],
            "extensions":extensions,"excludedHosts":c["excludedHosts"],"exceptions":c["exceptions"]["list"]
        });
        save_json(&self.root.join("browser-options.json"), &options)
    }
    pub fn default_parts(&self) -> PathBuf {
        self.root.join("parts")
    }
    fn dir(&self, id: &str) -> PathBuf {
        self.data
            .jobs
            .iter()
            .find(|j| j.id == id)
            .and_then(|j| j.temp_root.as_ref())
            .cloned()
            .unwrap_or_else(|| self.default_parts())
            .join(id)
    }
    pub fn settings(&mut self, s: Settings) -> Result<()> {
        s.validate()?;
        if s.parallel != self.data.settings.parallel {
            for q in &mut self.data.queues {
                if q.id == "main" {
                    q.parallel = s.parallel;
                }
            }
        }
        self.limit.set(s.limit);
        self.limit.networks.update(&s.network);
        for j in &self.data.jobs {
            if let Some(worker) = self.workers.get(&j.id) {
                worker.live.local.set(s.limiter.effective(j.limit));
            }
        }
        self.data.settings = s;
        self.save()
    }
    #[cfg(test)]
    pub fn add(&mut self, b: Batch) -> Result<()> {
        self.add_with(b, Overrides::default())
    }
    pub fn add_with(&mut self, b: Batch, options: Overrides) -> Result<()> {
        let queue = if options.queue.is_empty() {
            "main".to_owned()
        } else {
            options.queue
        };
        let q = self
            .data
            .queues
            .iter_mut()
            .find(|q| q.id == queue)
            .context("Unknown queue")?;
        let auth = (!options.login.is_empty()).then_some((options.login, options.password));
        ensure!(b.folder.is_absolute(), "Choose an absolute folder");
        let urls: Vec<_> = b
            .urls
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        ensure!(!urls.is_empty() && urls.len() <= 500, "Enter 1–500 URLs");
        if let Some(cfg) = &options.network {
            cfg.validate()?;
        }
        for (i, u) in urls.iter().enumerate() {
            Url::parse(u)
                .with_context(|| format!("URL #{}", i + 1))?
                .route(
                    options.proxy.as_ref().unwrap_or(&self.data.settings.proxy),
                    auth.clone(),
                )?;
        }
        ensure!(
            options.destinations.is_empty() || options.destinations.len() == urls.len(),
            "Mismatched destinations"
        );
        for dest in &options.destinations {
            ensure!(dest.folder.is_absolute(), "Choose an absolute folder");
            ensure!(
                matches!(
                    dest.category.as_str(),
                    "archive" | "music" | "video" | "image" | "document" | "other" | "program"
                ) || (dest.category.starts_with('@')
                    && dest.category.len() <= 160
                    && !dest.category.contains(':')),
                "Invalid category"
            );
        }
        if options.overwrite {
            ensure!(
                urls.len() == 1
                    && options.destinations.len() == 1
                    && safe_name(&options.destinations[0].name) == options.destinations[0].name
                    && self.data.jobs.iter().any(|j| j.state == Finished
                        && j.url == urls[0]
                        && j.folder == options.destinations[0].folder
                        && j.name == options.destinations[0].name),
                "Choose an existing completed download"
            );
        }
        let id = uid();
        for (i, u) in urls.iter().enumerate() {
            let dest = options.destinations.get(i);
            let name = if let Some(d) = dest
                && !d.name.is_empty()
            {
                safe_name(&d.name)
            } else if urls.len() == 1 && !b.name.trim().is_empty() {
                safe_name(&b.name)
            } else {
                suggested(u)
            };
            let category = dest.map_or_else(|| category(&name).to_owned(), |d| d.category.clone());
            let folder = dest.map_or_else(|| b.folder.clone(), |d| d.folder.clone());
            if options.remember && urls.len() == 1 {
                self.data.settings.display["paths"][&category] = serde_json::json!(&folder);
            }
            let job = Job {
                network: options.network.clone(),
                network_stats: Default::default(),
                network_lanes: Vec::new(),
                queue: queue.clone(),
                tried: 0,
                proxy: options.proxy.clone(),
                auth: auth.clone(),
                prefix: None,
                config: serde_json::Value::Null,
                temp_root: self.data.settings.display["options"]["tempDir"]
                    .as_str()
                    .filter(|v| !v.is_empty())
                    .map(PathBuf::from),
                overwrite: options.overwrite && urls.len() == 1,
                parts: vec![],
                limit: 0,
                temporary_limit: false,
                completion: crate::queue::Completion {
                    dialog: !b.later
                        && self.data.settings.display["options"]["showComplete"]
                            .as_bool()
                            .unwrap_or(self.data.settings.progress)
                        && urls.len() == 1,
                    ..Default::default()
                },
                tag: None,
                recheck: false,
                reveal: false,
                id: format!("{id}{i:03}"),
                auto_name: dest.is_none_or(|d| d.name.is_empty())
                    && (urls.len() != 1 || b.name.trim().is_empty()),
                url: u.to_string(),
                parent: options.parent.clone(),
                send_referer: false,
                referer: options.referers.get(*u).cloned().unwrap_or_default(),
                category,
                name,
                folder,
                state: if b.later { Waiting } else { Queued },
                added: now(),
                done: 0,
                total: dest.and_then(|d| d.size),
                rate: 0,
                lanes: 0,
                description: b.description.chars().take(500).collect(),
                resume: false,
                error: String::new(),
                retry: 0,
                phase: String::new(),
            };
            self.data.jobs.push(job);
        }
        if !b.later {
            q.enabled = true;
        }
        self.save()
    }
    pub fn schedule(&mut self, mut q: Queue) -> Result<String> {
        q.validate()?;
        let new = q.id.is_empty();
        if new {
            q.id = uid();
            q.enabled = false;
        }
        let id = q.id.clone();
        let prior = self.data.queues.iter_mut().find(|old| old.id == id);
        let changed = prior.as_ref().is_none_or(|old| old.start != q.start);
        let hold = q.start > 0 && changed;
        if hold {
            ensure!(q.start > now(), "Choose a future start");
        }
        if q.stop > 0 {
            ensure!(q.stop > now(), "Choose a future stop");
        }
        if let Some(old) = prior {
            q.enabled = old.enabled;
            *old = q;
        } else {
            ensure!(new, "Unknown queue");
            self.data.queues.push(q);
        }
        if hold {
            self.toggle_queue(&id, false)?;
        }
        self.save()?;
        Ok(id)
    }
    pub fn remove_queue(&mut self, id: &str) -> Result<()> {
        ensure!(
            !matches!(id, "main" | "sync")
                && !self
                    .data
                    .jobs
                    .iter()
                    .any(|j| j.queue == id && j.state == Running),
            "Stop the queue before deleting it"
        );
        self.data.queues.retain(|q| q.id != id);
        for j in &mut self.data.jobs {
            if j.queue == id {
                j.queue = "main".into();
                if j.state == Queued {
                    j.state = Waiting;
                }
            }
        }
        self.save()
    }
    // Explicit Start also resumes paused entries. Timers must respect manual pauses.
    pub fn manual_queue(&mut self, id: &str, enabled: bool) -> Result<()> {
        self.toggle_queue(id, enabled)?;
        if enabled {
            for j in &mut self.data.jobs {
                if j.queue == id && j.state == Paused {
                    j.state = Queued;
                    j.error.clear();
                    if let Some(w) = self.workers.get_mut(&j.id) {
                        w.after = Some(Queued);
                    }
                }
            }
        }
        Ok(())
    }
    pub fn toggle_queue(&mut self, id: &str, enabled: bool) -> Result<()> {
        let q = self
            .data
            .queues
            .iter_mut()
            .find(|q| q.id == id)
            .context("Unknown queue")?;
        if enabled || q.enabled {
            crate::config::sound(&self.data.settings, if enabled { 2 } else { 3 });
        }
        q.enabled = enabled;
        if !enabled {
            q.repeat_at = 0;
        }
        if enabled {
            for j in &mut self.data.jobs {
                if j.queue == id && id == "sync" && j.state == Finished {
                    j.recheck = true;
                    j.state = Queued;
                }
                if j.queue == id && j.state == Waiting {
                    j.state = Queued;
                }
            }
        } else {
            let ids = self
                .data
                .jobs
                .iter()
                .filter(|j| j.queue == id)
                .map(|j| j.id.clone())
                .collect::<Vec<_>>();
            self.halt(&ids, false, Queued);
        }
        self.dirty = true;
        Ok(())
    }
    pub fn assign(&mut self, ids: &[String], queue: &str) -> Result<()> {
        ensure!(
            queue.is_empty() || self.data.queues.iter().any(|q| q.id == queue),
            "Unknown queue"
        );
        for j in &mut self.data.jobs {
            if ids.contains(&j.id) && j.state != Running {
                j.queue = queue.into();
                if j.state != Finished {
                    j.state = if queue.is_empty() { Paused } else { Waiting };
                }
            }
        }
        self.save()
    }
    pub fn update_file(&mut self, q: &serde_json::Value) -> Result<()> {
        let text = |key: &str| q[key].as_str().unwrap_or_default();
        let id = text("id");
        let dir = self.dir(id);
        let j = self
            .data
            .jobs
            .iter_mut()
            .find(|j| j.id == id)
            .context("No such download")?;
        let path = Path::new(text("path"));
        let old = j.folder.join(&j.name);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .context("Choose a file name")?;
        ensure!(
            path.is_absolute() && sanitize(name) == name,
            "Choose a valid absolute file name"
        );
        let changed = text("url") != j.url;
        let change_login = !text("login").is_empty();
        let new_ref = text("referer") != j.referer;
        if changed || path != old || change_login || new_ref {
            ensure!(
                !self.workers.contains_key(id) && !matches!(j.state, Queued | Running),
                "Stop the download before editing it"
            );
        }
        let auth = if change_login {
            Some((text("login").to_owned(), text("password").to_owned()))
        } else if changed {
            None
        } else {
            j.auth.clone()
        };
        Url::parse(text("url"))?.route(
            j.proxy.as_ref().unwrap_or(&self.data.settings.proxy),
            auth.clone(),
        )?;
        if new_ref && !text("referer").is_empty() {
            Url::parse(text("referer"))?;
        }
        if path != old {
            let folder = path.parent().context("Choose a folder")?;
            if j.state == Finished {
                fs::create_dir_all(folder)?;
                ensure!(
                    !path.try_exists()?,
                    "A file already exists at the destination"
                );
                #[cfg(unix)]
                crate::unix::move_file(&old, path)?;
                #[cfg(windows)]
                unsafe {
                    windows::Win32::Storage::FileSystem::MoveFileExW(
                        &windows::core::HSTRING::from(old.as_os_str()),
                        &windows::core::HSTRING::from(path.as_os_str()),
                        windows::Win32::Storage::FileSystem::MOVEFILE_COPY_ALLOWED,
                    )?;
                }
            }
            j.overwrite = false;
            j.folder = folder.to_owned();
            j.name = name.to_owned();
            j.auto_name = false;
        }
        if changed {
            if j.state != Finished {
                transfer::clean(&dir);
                j.done = 0;
                j.total = None;
                j.parts.clear();
                j.resume = false;
                j.error.clear();
            }
            j.overwrite = false;
            j.prefix = None;
            j.url = text("url").to_owned();
            j.tag = None;
            j.send_referer = false;
        }
        if new_ref {
            j.referer = text("referer").to_owned();
            j.send_referer = !j.referer.is_empty()
        }
        j.auth = auth;
        j.description = text("description").chars().take(500).collect();
        self.save()
    }
    pub fn set_quota(&mut self, mut q: crate::quota::Quota) -> Result<()> {
        q.validate()?;
        let mut current = self.limit.quota.lock().unwrap();
        if current.enabled && q.enabled {
            q.used = current.used;
            q.start = current.start;
            q.warned = current.warned && q.mb == current.mb;
        } else {
            q.used = 0;
            q.start = now();
            q.warned = false
        }
        *current = q.clone();
        drop(current);
        self.data.quota = q;
        self.save()
    }
    pub fn file_settings(
        &mut self,
        id: &str,
        limit: u64,
        reveal: bool,
        remember: bool,
        completion: crate::queue::Completion,
    ) -> Result<()> {
        ensure!(limit <= 1_000_000, "Invalid speed limit");
        let j = self
            .data
            .jobs
            .iter_mut()
            .find(|j| j.id == id)
            .context("No such download")?;
        j.limit = limit;
        j.temporary_limit = !remember;
        j.completion = completion;
        j.reveal = reveal;
        if let Some(w) = self.workers.get(id) {
            w.live
                .local
                .set(self.data.settings.limiter.effective(limit));
        }
        self.save()
    }
    fn halt(&mut self, ids: &[String], all: bool, after: State) {
        for j in &mut self.data.jobs {
            if !all && !ids.contains(&j.id) {
                continue;
            }
            if j.temporary_limit {
                j.limit = 0;
            }
            if let Some(w) = self.workers.get_mut(&j.id) {
                w.after = Some(after);
                w.live.stop.store(true, Relaxed);
                j.phase.clear();
                j.rate = 0;
                j.state = after;
            } else if matches!(j.state, Queued | Running) {
                j.state = after;
            }
        }
    }
    pub fn action(&mut self, cmd: &str, ids: &[String]) -> Result<()> {
        match cmd {
            "start" => self.manual_queue("main", true)?,
            "stop" => self.toggle_queue("main", false)?,
            "pause" => self.halt(ids, false, Paused),
            "pauseAll" => self.halt(&[], true, Paused),
            "resume" | "later" | "again" => {
                let later = cmd == "later";
                for j in &mut self.data.jobs {
                    if ids.contains(&j.id)
                        && (j.state != Finished || cmd == "again")
                        && j.state != Running
                    {
                        if let Some(w) = self.workers.get_mut(&j.id) {
                            ensure!(cmd != "again", "Wait for the connection to close");
                            w.after = Some(if later { Waiting } else { Queued });
                        }
                        if cmd == "again" {
                            transfer::clean(
                                &j.temp_root
                                    .clone()
                                    .unwrap_or_else(|| self.root.join("parts"))
                                    .join(&j.id),
                            );
                            j.done = 0;
                            j.recheck = false;
                            j.total = None;
                            j.parts.clear();
                        }
                        j.state = if later { Waiting } else { Queued };
                        j.error.clear();
                        if !later
                            && let Some(q) = self.data.queues.iter_mut().find(|q| q.id == j.queue)
                        {
                            q.enabled = true;
                        }
                    }
                }
            }
            "qUp" | "qDown" => {
                let jobs = &mut self.data.jobs;
                if let Some(i) = jobs.iter().position(|j| ids.contains(&j.id)) {
                    let same =
                        |&n: &usize| jobs[n].queue == jobs[i].queue && jobs[n].state != Finished;
                    let next = if cmd == "qUp" {
                        (0..i).rev().find(same)
                    } else {
                        (i + 1..jobs.len()).find(same)
                    };
                    if let Some(n) = next {
                        jobs.swap(i, n)
                    }
                }
            }
            "up" | "down" => {
                let up = cmd == "up";
                let jobs = &mut self.data.jobs;
                for i in 1..jobs.len() {
                    let hi = if up { i } else { jobs.len() - i };
                    let (a, b) = if up { (hi, hi - 1) } else { (hi - 1, hi) };
                    if ids.contains(&jobs[a].id) && !ids.contains(&jobs[b].id) {
                        jobs.swap(a, b);
                    }
                }
            }
            "remove" | "clear" => {
                let clear = cmd == "clear";
                ensure!(
                    clear || !ids.iter().any(|id| self.workers.contains_key(id)),
                    "Pause active downloads first"
                );
                let root = self.root.join("parts");
                self.data.jobs.retain(|j| {
                    let remove = if clear {
                        j.state == Finished
                    } else {
                        ids.contains(&j.id)
                    };
                    if remove {
                        transfer::clean(&j.temp_root.as_ref().unwrap_or(&root).join(&j.id));
                    }
                    !remove
                });
            }
            _ => bail!("Unknown command"),
        }
        self.save()
    }

    fn launch(&mut self, i: usize) -> Result<()> {
        let live = Arc::new(Progress::default());
        let limit = self.limit.clone();
        let conns = crate::config::connections(&self.data.settings, &self.data.jobs[i].url);
        let dir = self.dir(&self.data.jobs[i].id);
        let j = &mut self.data.jobs[i];
        j.tried = now();
        let mut job = j.clone();
        let network = job
            .network
            .get_or_insert_with(|| self.data.settings.network.clone());
        j.network_lanes.clear();
        if network.enabled {
            *live.network.totals.lock().unwrap() = j.network_stats.clone();
        }
        j.prefix = None;
        job.config = self.data.settings.display["options"].clone();
        if job.proxy.is_none() {
            job.proxy = Some(crate::config::route(&self.data.settings, &j.url));
        }
        let retries = self
            .data
            .queues
            .iter()
            .find(|q| q.id == j.queue)
            .map_or(2, |q| q.retries);
        live.local
            .set(self.data.settings.limiter.effective(j.limit));
        let run = live.clone();
        let thread = thread::Builder::new()
            .name("download".into())
            .spawn(move || transfer::download(&job, dir, conns, run, limit, retries))?;
        j.state = Running;
        j.error.clear();
        j.retry = 0;
        j.phase = "connecting".into();
        self.workers.insert(
            j.id.clone(),
            Worker {
                live,
                thread,
                sample: Instant::now(),
                prev: 0,
                last_data: Instant::now(),
                after: None,
            },
        );
        Ok(())
    }
    pub fn tick(&mut self) -> Result<bool> {
        let mut changed = false;
        let time = now();
        {
            let mut quota = self.limit.quota.lock().unwrap();
            quota.advance(time);
            if quota.enabled && quota.warn && !quota.warned && quota.used >= quota.cap() * 9 / 10 {
                quota.warned = true;
                self.warn_quota = true;
                changed = true;
            }
            changed |= quota.blocked() != self.data.quota.blocked();
            self.data.quota = quota.clone();
        }
        if !self.closing {
            let events = self
                .data
                .queues
                .iter_mut()
                .filter_map(|q| q.advance(time).map(|run| (q.id.clone(), run)))
                .collect::<Vec<_>>();
            for (id, run) in events {
                self.toggle_queue(&id, run)?;
                changed = true;
            }
        }
        let mut finished = vec![];
        let active = !self.workers.is_empty();
        for j in &mut self.data.jobs {
            if self.workers.is_empty() {
                break;
            }
            let Some(w) = self.workers.get_mut(&j.id) else {
                continue;
            };
            let live = &w.live;
            let lanes = live.lanes.load(Relaxed);
            if live.network_active.load(Relaxed) {
                j.network_stats
                    .clone_from(&live.network.totals.lock().unwrap());
                j.network_lanes = live.network.lanes.lock().unwrap()[..lanes as usize].to_vec();
            }
            if lanes > 0 {
                j.lanes = lanes;
                j.total = *live.size.lock().unwrap();
                j.done = live.done.load(Relaxed);
                j.resume = live.resume.load(Relaxed);
                j.parts = live.parts[..lanes as usize]
                    .iter()
                    .map(|n| n.load(Relaxed))
                    .collect();
            }
            j.retry = live.retry.load(Relaxed);
            if w.after.is_none() {
                j.phase = if live.joining.load(Relaxed) {
                    "joining"
                } else if j.lanes == 0 {
                    "connecting"
                } else {
                    ""
                }
                .into();
            }
            let dt = w.sample.elapsed().as_secs_f64();
            if w.after.is_none() && dt >= 1.0 {
                let delta = j.done.saturating_sub(w.prev.max(live.base.load(Relaxed)));
                if delta > 0 {
                    let rate = delta as f64 / dt;
                    j.rate = if j.rate == 0 {
                        rate
                    } else {
                        0.72 * j.rate as f64 + 0.28 * rate
                    } as u64;
                    w.last_data = Instant::now();
                } else if w.last_data.elapsed().as_secs() >= 4 {
                    j.rate = 0;
                }
                w.prev = j.done;
                w.sample = Instant::now();
            }
            if !w.thread.is_finished() {
                continue;
            }
            let w = self.workers.remove(&j.id).unwrap();
            let result = w
                .thread
                .join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("Worker stopped")));
            j.lanes = 0;
            if w.live.network_active.load(Relaxed) {
                j.network_stats
                    .clone_from(&w.live.network.totals.lock().unwrap());
                j.network_lanes = w.live.network.lanes.lock().unwrap()
                    [..w.live.lanes.load(Relaxed) as usize]
                    .to_vec();
            }
            j.rate = 0;
            j.phase.clear();
            j.retry = 0;
            match result {
                Ok(path) => {
                    j.parts = w.live.parts[..w.live.lanes.load(Relaxed) as usize]
                        .iter()
                        .map(|n| n.load(Relaxed))
                        .collect();
                    j.recheck = false;
                    j.overwrite = false;
                    if w.live.unchanged.load(Relaxed) {
                        j.state = Finished;
                        continue;
                    }
                    crate::config::sound(&self.data.settings, 0);
                    j.tag = w.live.tag.lock().unwrap().clone();
                    self.completed.push((
                        CompletionSource::Download(j.id.clone()),
                        j.completion.clone(),
                    ));
                    if j.reveal {
                        self.reveals.push(path.clone());
                    }
                    finished.push((j.queue.clone(), path.clone()));
                    j.name = path.file_name().unwrap().to_string_lossy().into_owned();
                    if j.auto_name && j.category == category(&suggested(&j.url)) {
                        j.category = category(&j.name).into();
                    }
                    j.done = w.live.done.load(Relaxed);
                    j.total = Some(j.done);
                    j.state = Finished;
                }
                Err(_) if w.after.is_some() => {
                    j.state = w.after.unwrap();
                    if !j.resume {
                        j.done = 0;
                    }
                }
                Err(e) => {
                    crate::config::sound(&self.data.settings, 1);
                    j.state = Failed;
                    j.error = format!("{e:#}");
                    if !j.resume {
                        j.done = 0;
                    }
                }
            }
            changed = true;
        }
        let mut completed_queues = std::collections::HashSet::new();
        for (id, path) in finished {
            if !completed_queues.insert(id.clone()) {
                continue;
            }
            if let Some(q) = self.data.queues.iter().find(|q| q.id == id)
                && !self
                    .data
                    .jobs
                    .iter()
                    .any(|j| j.queue == id && matches!(j.state, Queued | Running))
            {
                crate::config::sound(&self.data.settings, 3);
                self.completed.push((
                    CompletionSource::Queue(q.name.clone()),
                    q.completion.clone(),
                ));
                if q.reveal {
                    self.reveals.push(path);
                }
                if q.exit
                    && !self
                        .data
                        .jobs
                        .iter()
                        .any(|j| matches!(j.state, Running | Queued))
                {
                    self.exit = true;
                }
            }
        }
        while !self.closing
            && !self.data.quota.blocked()
            && self.workers.len() < self.data.settings.parallel
            && self.data.jobs.iter().any(|j| j.state == Queued)
        {
            let eligible = self
                .data
                .queues
                .iter()
                .filter(|q| {
                    q.enabled
                        && self
                            .data
                            .jobs
                            .iter()
                            .filter(|j| j.queue == q.id && j.state == Running)
                            .count()
                            < q.parallel
                })
                .map(|q| &q.id)
                .collect::<Vec<_>>();
            let Some(i) = self.data.jobs.iter().position(|j| {
                j.state == Queued
                    && !self.workers.contains_key(&j.id)
                    && (j.queue.is_empty() || eligible.contains(&&j.queue))
            }) else {
                break;
            };
            self.launch(i)?;
            changed = true;
        }
        self.dirty |= active || changed;
        if changed || (self.dirty && self.last_save.elapsed().as_secs() > 2) {
            self.save()?;
        }
        Ok(changed || active)
    }
    pub fn shutdown(&mut self) -> Result<()> {
        self.closing = true;
        for w in self.workers.values_mut() {
            w.after.get_or_insert(Queued);
            w.live.stop.store(true, Relaxed);
        }
        while !self.workers.is_empty() {
            self.tick()?;
            thread::sleep(std::time::Duration::from_millis(50));
        }
        self.save()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_names() {
        assert_eq!(suggested("https://a/%D8%A2.zip?x=3#abc"), "آ.zip");
        assert_eq!(suggested("https://a"), "download.bin");
        assert_eq!(safe_name("..\\aux:foo"), "_aux_foo");
        assert_eq!(safe_name("con.pdf"), "_con.pdf");
        assert_eq!(safe_name("../..."), "_");
        assert_eq!(category("abc.MKV"), "video");
    }
    #[test]
    fn urls() {
        for u in [
            "file:///a",
            "ftp://b",
            "https://a@b",
            "http://x\r\nbad: foo",
            "https:///",
        ] {
            assert!(Url::parse(u).is_err());
        }
        assert!(Url::parse("https://example.org/a?b=c").is_ok());
    }
}
