#[cfg(windows)]
use crate::http;
use crate::{
    http::{Response, Url},
    model::{Job, save_json},
    network::{Adapter, Counters, Limits, Plan},
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::MoveFileW;

#[derive(Default)]
pub struct Limit {
    pub networks: Limits,
    pub kib: AtomicU64,
    pub quota: Mutex<crate::quota::Quota>,
    next: Mutex<Option<Instant>>,
}
impl Limit {
    // All workers reserve time from one shared clock, including parallel parts.
    fn consume(&self, n: usize, run: &Progress) -> Result<()> {
        let rate = self.kib.load(Relaxed) * 1024;
        if rate == 0 {
            return Ok(());
        }
        let end = {
            let mut next = self.next.lock().unwrap();
            let now = Instant::now();
            let end =
                next.unwrap_or(now).max(now) + Duration::from_secs_f64(n as f64 / rate as f64);
            *next = Some(end);
            end
        };
        while Instant::now() < end && self.kib.load(Relaxed) * 1024 == rate {
            run.check()?;
            thread::sleep(
                end.saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(40)),
            );
        }
        Ok(())
    }
    pub fn set(&self, kib: u64) {
        if self.kib.swap(kib, Relaxed) != kib {
            *self.next.lock().unwrap() = None;
        }
    }
}

#[derive(Default)]
pub struct Progress {
    pub network: Counters,
    pub network_active: AtomicBool,
    pub parts: [AtomicU64; 32],
    pub local: Limit,
    pub stop: AtomicBool,
    pub done: AtomicU64,
    pub size: Mutex<Option<u64>>,
    pub lanes: AtomicU64,
    pub resume: AtomicBool,
    pub joining: AtomicBool,
    pub retry: AtomicU64,
    pub base: AtomicU64,
    pub tag: Mutex<Option<String>>,
    pub modified: Mutex<Option<String>>,
    pub unchanged: AtomicBool,
}
impl Progress {
    fn check(&self) -> Result<()> {
        ensure!(!self.stop.load(Relaxed), "Interrupted");
        Ok(())
    }
    fn reset(&self, size: Option<u64>, lanes: u64, resumable: bool, done: u64) {
        for n in &self.parts {
            n.store(0, Relaxed);
        }
        self.done.store(done, Relaxed);
        self.base.store(done, Relaxed);
        *self.size.lock().unwrap() = size;
        self.lanes.store(lanes, Relaxed);
        self.resume.store(resumable, Relaxed);
    }
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Manifest {
    url: String,
    tag: String,
    total: u64,
    count: u64,
}

fn span(total: u64, count: u64, i: u64) -> (u64, u64) {
    // Half-open intervals avoid gaps even when the size is not divisible by count.
    let boundary = |x: u64| (total as u128 * x as u128 / count as u128) as u64;
    (boundary(i), boundary(i + 1))
}

pub fn clean(dir: &Path) {
    for i in 0..32 {
        let _ = fs::remove_file(dir.join(format!("{i}.part")));
    }
    let _ = fs::remove_file(dir.join("resume.json"));
    let _ = fs::remove_file(dir.join("resume.tmp"));
    let _ = fs::remove_dir(dir);
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn scratch(job: &Job) -> Result<(Scratch, File)> {
    let path = job
        .folder
        .join(format!(".nut-{}-{}.tmp", job.id, crate::model::now()));
    let file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .context("Cannot create download file")?;
    Ok((Scratch(path), file))
}

fn publish(job: &Job, scratch: Scratch, mut file: File, run: &Progress) -> Result<PathBuf> {
    file.flush()?;
    if let Some(date) = run.modified.lock().unwrap().as_ref() {
        #[cfg(unix)]
        crate::unix::set_modified(&file, date);
        #[cfg(windows)]
        {
            use std::os::windows::fs::FileTimesExt;
            use windows_sys::Win32::{
                Networking::WinHttp::WinHttpTimeToSystemTime, System::Time::SystemTimeToFileTime,
            };
            let mut st = Default::default();
            let mut ft = Default::default();
            if unsafe {
                WinHttpTimeToSystemTime(http::wide(date).as_ptr(), &mut st) != 0
                    && SystemTimeToFileTime(&st, &mut ft) != 0
            } {
                let ticks = (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime);
                if let Some(delta) = ticks.checked_sub(116_444_736_000_000_000) {
                    let date = std::time::UNIX_EPOCH
                        + Duration::new(delta / 10000000, (delta % 10000000) as u32 * 100);
                    let _ = file.set_times(fs::FileTimes::new().set_created(date));
                }
            }
        }
    }
    file.sync_all()?;
    drop(file);
    run.check()?;
    // Mark downloaded files as Internet content on volumes supporting ADS.
    #[cfg(windows)]
    {
        let mut stream = scratch.0.as_os_str().to_os_string();
        stream.push(":Zone.Identifier");
        let _ = fs::write(stream, b"[ZoneTransfer]\r\nZoneId=3\r\n");
    }
    let name = Path::new(&job.name);
    let stem = name.file_stem().unwrap_or_default().to_string_lossy();
    let ext = name
        .extension()
        .map(|x| format!(".{}", x.to_string_lossy()))
        .unwrap_or_default();
    #[cfg(windows)]
    let from = http::wide(&scratch.0.to_string_lossy());
    for i in 0..10000 {
        run.check()?;
        let path = job.folder.join(if i == 0 {
            job.name.clone()
        } else {
            format!("{stem} ({i}){ext}")
        });
        #[cfg(unix)]
        let e = {
            if i == 0 && job.overwrite {
                fs::rename(&scratch.0, &path)?;
                return Ok(path);
            }
            match crate::unix::publish(&scratch.0, &path) {
                Ok(()) => return Ok(path),
                Err(e) => e,
            }
        };
        #[cfg(windows)]
        let e = {
            let to = http::wide(&path.to_string_lossy());
            if i == 0 && job.overwrite {
                unsafe {
                    windows::Win32::Storage::FileSystem::MoveFileExW(
                        &windows::core::HSTRING::from(scratch.0.as_os_str()),
                        &windows::core::HSTRING::from(path.as_os_str()),
                        windows::Win32::Storage::FileSystem::MOVEFILE_REPLACE_EXISTING,
                    )?;
                }
                return Ok(path);
            }
            // MoveFileW atomically refuses to replace an existing destination.
            if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } != 0 {
                return Ok(path);
            }
            std::io::Error::last_os_error()
        };
        if e.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(e.into());
        }
    }
    bail!("Too many files with the same name")
}

fn stream_body(
    mut resp: Response,
    file: &mut File,
    expected: Option<u64>,
    run: &Progress,
    limit: &Limit,
    lane: usize,
    adapter: Option<&Adapter>,
) -> Result<()> {
    let network_limit = adapter.map(|a| {
        run.network.lanes.lock().unwrap()[lane].clone_from(&a.name);
        limit.networks.get(&a.id)
    });
    let mut received = 0u64;
    let mut buf = vec![0; 65536];
    loop {
        run.check()?;
        let overall = limit.kib.load(Relaxed);
        let one = run.local.kib.load(Relaxed);
        let network = network_limit.as_ref().map_or(0, |l| l.kib.load(Relaxed));
        let cap = match [overall, one, network]
            .into_iter()
            .filter(|k| *k > 0)
            .min()
            .unwrap_or(0)
        {
            0 => buf.len(),
            k => (k as usize * 64).clamp(128, buf.len()),
        };
        if expected == Some(received) {
            ensure!(resp.read(&mut buf[..1])? == 0, "Oversized response");
            break;
        }
        let (cap, stamp) = loop {
            let claim = limit.quota.lock().unwrap().reserve(cap);
            if claim.0 > 0 {
                break claim;
            }
            run.check()?;
            thread::sleep(Duration::from_millis(60));
        };
        let res = resp.read(&mut buf[..cap]);
        if stamp > 0 {
            let mut quota = limit.quota.lock().unwrap();
            if quota.start == stamp {
                quota.used = quota
                    .used
                    .saturating_sub((cap - res.as_ref().copied().unwrap_or_default()) as u64);
            }
        }
        let got = res?;
        run.check()?;
        if got == 0 {
            break;
        }
        received += got as u64;
        ensure!(expected.is_none_or(|n| received <= n), "Oversized response");
        limit.consume(got, run)?;
        run.local.consume(got, run)?;
        if let Some(l) = &network_limit {
            l.consume(got, run)?;
        }
        run.check()?;
        file.write_all(&buf[..got])?;
        if let Some(a) = adapter {
            run.network.record(a, got);
        }
        run.done.fetch_add(got as u64, Relaxed);
        run.parts[lane].fetch_add(got as u64, Relaxed);
    }
    ensure!(expected.is_none_or(|n| n == received), "Truncated response");
    file.flush()?;
    Ok(())
}

struct Parts<'a> {
    plan: Option<&'a Plan>,
    url: &'a Url,
    meta: &'a Manifest,
    dir: &'a Path,
    run: &'a Progress,
    limit: &'a Limit,
}
impl Parts<'_> {
    fn part(&self, i: u64) -> Result<()> {
        let (start, end) = span(self.meta.total, self.meta.count, i);
        let path = self.dir.join(format!("{i}.part"));
        let mut f = OpenOptions::new().append(true).create(true).open(path)?;
        let prior = f.metadata()?.len();
        self.run.parts[i as usize].store(prior, Relaxed);
        let mut from = start + prior;
        if from == end {
            return Ok(());
        }
        if let Some(plan) = self.plan {
            // Keep the existing resume file format. Each worker appends contiguous,
            // validated subranges to its own part, even after switching networks.
            let block = ((end - start) / 4).clamp(128 * 1024, 4 * 1024 * 1024);
            let mut failures = 0;
            while from < end {
                self.run.check()?;
                let (a, size) = plan.take((end - from).min(block))?;
                let until = from + size;
                let started = Instant::now();
                let result = self.range(&mut f, i, from, until, Some(&a));
                plan.finish(&a, until - from, started.elapsed(), result.is_ok());
                if let Err(e) = result {
                    self.run.check()?;
                    failures += 1;
                    let written = f.metadata()?.len();
                    if plan.all_failed() || failures >= 8 || start + written >= until {
                        return Err(e);
                    }
                    from = start + written;
                } else {
                    from = until;
                    failures = 0;
                }
            }
        } else {
            self.range(&mut f, i, from, end, None)?;
        }
        f.sync_data()?;
        Ok(())
    }
    fn range(
        &self,
        f: &mut File,
        i: u64,
        from: u64,
        end: u64,
        adapter: Option<&Adapter>,
    ) -> Result<()> {
        self.run.check()?;
        let routed = adapter.map(|a| self.url.on(a));
        let res = routed
            .as_ref()
            .unwrap_or(self.url)
            .request(Some((from, end - 1)), Some(&self.meta.tag))?;
        ensure!(
            res.status == 206 && res.range() == Some((from, end - 1, self.meta.total)),
            "Invalid range or file changed (HTTP {})",
            res.status
        );
        ensure!(
            res.tag()
                .map_or(adapter.is_none(), |tag| tag == self.meta.tag),
            "Remote file changed"
        );
        ensure!(
            res.len().is_none_or(|len| len == end - from),
            "Wrong range length"
        );
        stream_body(
            res,
            f,
            Some(end - from),
            self.run,
            self.limit,
            i as usize,
            adapter,
        )
    }
    fn download(&self) -> Result<()> {
        thread::scope(|s| {
            let workers: Vec<_> = (0..self.meta.count)
                .map(|i| s.spawn(move || self.part(i)))
                .collect();
            for w in workers {
                w.join().map_err(|_| anyhow::anyhow!("Worker error"))??;
            }
            Ok(())
        })
    }
    fn merge(&self, job: &Job) -> Result<PathBuf> {
        self.run.joining.store(true, Relaxed);
        let (temp, mut out) = scratch(job)?;
        let mut buf = vec![0u8; 256 * 1024];
        for i in 0..self.meta.count {
            let (start, end) = span(self.meta.total, self.meta.count, i);
            let mut input = File::open(self.dir.join(format!("{i}.part")))?;
            ensure!(input.metadata()?.len() == end - start, "Incomplete segment");
            loop {
                self.run.check()?;
                let n = input.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n])?;
            }
        }
        ensure!(
            out.metadata()?.len() == self.meta.total,
            "File size mismatch"
        );
        publish(job, temp, out, self.run)
    }
}

fn attempt(
    job: &Job,
    url: &Url,
    dir: &Path,
    connections: u64,
    run: &Progress,
    limit: &Limit,
) -> Result<PathBuf> {
    run.check()?;
    let plan = job.network.as_ref().map(Plan::new).transpose()?.flatten();
    run.network_active.store(plan.is_some(), Relaxed);
    let (probe, mut source) = if let Some(p) = &plan {
        let (r, a) = p.probe(url, Some((0, 0)))?;
        (r, Some(a))
    } else {
        (url.request(Some((0, 0)), None)?, None)
    };
    if job.config["creationDate"] == true {
        *run.modified.lock().unwrap() = probe.header(crate::http::LAST_MODIFIED);
    }
    run.check()?;
    if matches!(probe.status, 200 | 206) {
        let tag = probe.tag();
        let previous = job.folder.join(&job.name);
        let remote_size = if probe.status == 206 {
            probe.range().map(|(_, _, total)| total)
        } else {
            probe.len()
        };
        if job.recheck
            && previous.is_file()
            && job.total == fs::metadata(&previous).ok().map(|m| m.len())
            && remote_size.is_none_or(|n| Some(n) == job.total)
            && (tag.is_none() || tag == job.tag)
        {
            run.unchanged.store(true, Relaxed);
            run.done.store(job.done, Relaxed);
            return Ok(previous);
        }
        *run.tag.lock().unwrap() = tag;
    }
    let mut named;
    let job = if job.auto_name
        && let Some(s) = probe.disposition()
        && let Some(name) = crate::model::from_disposition(&s)
    {
        named = job.clone();
        named.name = name;
        &named
    } else {
        job
    };
    if probe.status == 206
        && let Some((0, 0, total)) = probe.range()
        && total > 0
        && let Some(tag) = probe.tag()
    {
        drop(probe);
        let path = dir.join("resume.json");
        let prior = fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Manifest>(&b).ok());
        let mut meta = Manifest {
            url: job.url.clone(),
            tag,
            total,
            count: connections.clamp(1, 32).min((total / 262144).max(1)),
        };
        if let Some(old) = prior.as_ref()
            && old.tag == meta.tag
            && old.total == total
            && old.url == job.url
            && (1..=32.min(total)).contains(&old.count)
        {
            meta.count = old.count;
        }
        let ignore_date = job.config["ignoreTime"] == true
            && prior.as_ref().is_some_and(|old| {
                old.url == meta.url
                    && old.total == total
                    && !old.tag.starts_with('"')
                    && !meta.tag.starts_with('"')
                    && (1..=32.min(total)).contains(&old.count)
            });
        if ignore_date {
            meta.count = prior.as_ref().unwrap().count;
            save_json(&path, &meta)?;
        } else if prior.as_ref() != Some(&meta) {
            clean(dir);
            fs::create_dir_all(dir)?;
            for i in 0..meta.count {
                File::create(dir.join(format!("{i}.part")))?;
            }
            if let Some(seed) = &job.prefix
                && seed.url == meta.url
                && seed.tag == meta.tag
                && seed.total == total
                && seed.bytes.len() as u64 <= total / meta.count
            {
                fs::write(dir.join("0.part"), &seed.bytes)?;
            }
            save_json(&path, &meta)?;
        }
        let mut done = 0;
        for i in 0..meta.count {
            let (a, b) = span(total, meta.count, i);
            let p = dir.join(format!("{i}.part"));
            let n = fs::metadata(&p).map(|m| m.len()).unwrap_or_default();
            if n > b - a {
                File::create(&p)?;
            } else {
                done += n;
            }
        }
        run.reset(Some(total), meta.count, true, done);
        let parts = Parts {
            plan: plan.as_ref(),
            url,
            meta: &meta,
            dir,
            run,
            limit,
        };
        parts.download()?;
        parts.merge(job)
    } else {
        // A server can ignore Range, refuse it, or lack a stable validator.
        // Never splice a previous representation into a fresh full-body response.
        let mut res = match probe.status {
            200 => probe,
            206 | 400 | 405 | 416 | 501 => {
                drop(probe);
                if let Some(p) = &plan {
                    let (r, a) = p.probe(url, None)?;
                    source = Some(a);
                    r
                } else {
                    url.request(None, None)?
                }
            }
            code => bail!("HTTP {code}"),
        };
        let mut tried = std::collections::HashSet::new();
        loop {
            ensure!(res.status == 200, "HTTP {}", res.status);
            let len = res.len();
            run.reset(len, 1, false, 0);
            let (temp, mut out) = scratch(job)?;
            match stream_body(res, &mut out, len, run, limit, 0, source.as_ref()) {
                Ok(()) => return publish(job, temp, out, run),
                Err(e) => {
                    run.check()?;
                    let (Some(p), Some(a)) = (&plan, &source) else {
                        return Err(e);
                    };
                    p.retire(a);
                    if !tried.insert(a.id.clone()) || p.all_failed() {
                        return Err(e);
                    }
                    // This server cannot resume. Discard the partial response before retrying.
                    drop(out);
                    drop(temp);
                    let (next, adapter) = p.probe(url, None)?;
                    *run.tag.lock().unwrap() = next.tag();
                    if job.config["creationDate"] == true {
                        *run.modified.lock().unwrap() = next.header(crate::http::LAST_MODIFIED);
                    }
                    res = next;
                    source = Some(adapter);
                }
            }
        }
    }
}

pub fn download(
    job: &Job,
    dir: PathBuf,
    connections: u64,
    run: Arc<Progress>,
    limit: Arc<Limit>,
    retries: u64,
) -> Result<PathBuf> {
    let mut url = crate::config::request(
        &job.url,
        job.proxy.as_ref().context("Missing connection mode")?,
        job.auth.clone(),
        &job.config,
    )?;
    if job.send_referer {
        url.referer = Some(job.referer.clone());
    }
    fs::create_dir_all(&job.folder)?;
    let mut last = None;
    for retry in 0..=retries {
        run.check()?;
        run.joining.store(false, Relaxed);
        run.retry.store(retry, Relaxed);
        match attempt(job, &url, &dir, connections, &run, &limit) {
            Ok(path) => {
                clean(&dir);
                return Ok(path);
            }
            Err(e) => {
                if retry == retries
                    || matches!(
                        e.to_string().as_str(),
                        "HTTP 401" | "HTTP 403" | "HTTP 404" | "HTTP 410"
                    )
                {
                    return Err(e);
                }
                last = Some(e);
                for _ in 0..(10 << retry.min(4)) {
                    run.check()?;
                    thread::sleep(Duration::from_millis(80));
                }
            }
        }
    }
    Err(last.unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage() {
        for n in 1..=32 {
            for total in [n, 33, 500003, 987654321987, u64::MAX] {
                let mut at = 0;
                for i in 0..n {
                    let (a, b) = span(total, n, i);
                    assert_eq!(at, a);
                    assert!(a < b);
                    at = b;
                }
                assert_eq!(at, total);
            }
        }
    }
}
