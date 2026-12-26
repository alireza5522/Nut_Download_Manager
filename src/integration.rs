//! End-to-end transfers against an actual loopback HTTP server, no Internet required.
use crate::model::{Batch, Manager, State::*};
use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
const LEN: usize = 1_234_567;
fn body(rev: usize) -> Vec<u8> {
    (0..LEN)
        .map(|i| (i.wrapping_mul(17) + i / 139 + rev) as u8)
        .collect()
}
#[derive(Default)]
struct Log {
    revision: AtomicUsize,
    ranges: Mutex<Vec<(usize, usize)>>,
    cut: AtomicUsize,
}
struct Site {
    root: PathBuf,
    url: String,
    log: Arc<Log>,
    addr: std::net::SocketAddr,
}
impl Drop for Site {
    fn drop(&mut self) {
        let _ = TcpStream::connect(self.addr);
        let _ = fs::remove_dir_all(&self.root);
    }
}
fn respond(mut stream: TcpStream, log: Arc<Log>) -> std::io::Result<()> {
    let mut req = vec![];
    let mut one = [0];
    while !req.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut one)?;
        req.push(one[0]);
    }
    let req = String::from_utf8_lossy(&req).to_lowercase();
    let rev = log.revision.load(Relaxed);
    let data = body(rev);
    let range = req
        .lines()
        .find_map(|s| s.strip_prefix("range: bytes="))
        .and_then(|s| s.split_once('-'))
        .map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap()));
    if req.starts_with("get /missing") {
        return stream.write_all(
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
    }
    if req.starts_with("get /empty") {
        return stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    }
    if req.starts_with("get /attachment") {
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Disposition: attachment; filename=\"fallback.zip\"; filename*=UTF-8''%D8%A2.zip\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc")?;
        return Ok(());
    }
    if req.starts_with("get /stream") {
        stream.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")?;
        return stream.write_all(&data);
    }
    if let Some((a, b)) = range
        && !req.starts_with("get /plain")
    {
        log.ranges.lock().unwrap().push((a, b));
        let offset = if req.starts_with("get /bad") && b > 0 {
            a + 1
        } else {
            a
        };
        write!(
            stream,
            "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nETag: \"{rev}\"\r\nContent-Range: bytes {offset}-{b}/{LEN}\r\nConnection: close\r\n\r\n",
            b - a + 1
        )?;
        if req.starts_with("get /cut") && b > 0 && log.cut.fetch_add(1, Relaxed) == 0 {
            return stream.write_all(&data[a..a + 8192]);
        }
        stream.write_all(&data[a..=b])?;
    } else {
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {LEN}\r\nConnection: close\r\n\r\n"
        )?;
        stream.write_all(&data)?;
    }
    Ok(())
}
impl Site {
    fn start() -> Self {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let log = Arc::new(Log::default());
        let weak = Arc::downgrade(&log);
        thread::spawn(move || {
            for stream in l.incoming().flatten() {
                let Some(log) = weak.upgrade() else {
                    break;
                };
                thread::spawn(move || {
                    let _ = respond(stream, log);
                });
            }
        });
        let root = std::env::temp_dir().join(format!(
            "nut-test-{}-{}",
            addr.port(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        Self {
            root,
            url: format!("http://{addr}"),
            addr,
            log,
        }
    }
    fn open(&self) -> Manager {
        Manager::load(self.root.join("db"), self.root.clone()).unwrap()
    }
    fn add(&self, m: &mut Manager, name: &str, later: bool) {
        m.add(Batch {
            urls: format!("{}/{}", self.url, name),
            folder: self.root.clone(),
            name: String::new(),
            later,
            description: String::new(),
        })
        .unwrap();
    }
    fn check(&self, name: &str, rev: usize) {
        let got = fs::read(self.root.join(name)).unwrap();
        assert_eq!(got.len(), LEN);
        assert!(got == body(rev), "byte mismatch");
    }
}
fn until(m: &mut Manager, cond: impl Fn(&Manager) -> bool) {
    let t = Instant::now();
    loop {
        m.tick().unwrap();
        if cond(m) {
            break;
        }
        assert!(t.elapsed().as_secs() < 12, "{:?}", m.data.jobs);
        thread::sleep(Duration::from_millis(12));
    }
}
#[test]
fn completion_dialog_tracks_the_final_file_and_ignores_queue_events() {
    let site = Site::start();
    let mut m = site.open();
    fs::write(site.root.join("plain.bin"), b"keep").unwrap();
    site.add(&mut m, "plain.bin", false);
    let id = m.data.jobs[0].id.clone();
    // A user-defined queue can have the same name as a job ID.
    m.data.queues[0].name = id.clone();
    m.data.queues[0].completion.dialog = true;
    until(&mut m, |m| m.data.jobs[0].state == Finished);
    assert_eq!(m.data.jobs[0].name, "plain (1).bin");
    let events = crate::completion_windows(&m);
    assert_eq!(events.len(), 1);
    let params = events[0].1.as_ref().unwrap();
    assert_eq!(params["id"], id);
    assert_eq!(params["kind"], "complete");
    m.completed.clear();
    m.tick().unwrap();
    assert!(crate::completion_windows(&m).is_empty());
    let mut settings = m.data.settings.clone();
    settings.display["options"]["showComplete"] = serde_json::json!(false);
    m.settings(settings).unwrap();
    drop(m);
    let mut m = site.open();
    assert!(crate::completion_windows(&m).is_empty());
    site.add(&mut m, "empty.bin", false);
    until(&mut m, |m| m.data.jobs[1].state == Finished);
    assert_eq!(
        crate::completion_windows(&m),
        vec![(m.data.jobs[1].id.clone(), None)]
    );
}

#[test]
fn fallback_queue_and_existing_file() {
    let s = Site::start();
    let mut m = s.open();
    fs::write(s.root.join("plain.bin"), "old").unwrap();
    for name in ["plain.bin", "stream.bin", "empty.bin"] {
        s.add(&mut m, name, true);
    }
    m.tick().unwrap();
    assert!(m.data.jobs.iter().all(|j| j.state == Waiting));
    m.schedule(crate::queue::Queue {
        start: crate::model::now() + 180,
        ..Default::default()
    })
    .unwrap();
    assert!(!m.data.queues[0].enabled);
    until(&mut m, |m| m.data.jobs.iter().all(|j| j.state == Finished));
    s.check("plain (1).bin", 0);
    s.check("stream.bin", 0);
    assert_eq!(fs::read(s.root.join("plain.bin")).unwrap(), b"old");
    assert_eq!(fs::metadata(s.root.join("empty.bin")).unwrap().len(), 0);
    m.action("clear", &[]).unwrap();
    assert!(s.open().data.jobs.is_empty());
    s.check("plain (1).bin", 0);
}
fn paused(s: &Site) -> String {
    let mut m = s.open();
    let mut opt = m.data.settings.clone();
    opt.limit = 512;
    m.settings(opt).unwrap();
    s.add(&mut m, "big.zip", false);
    let id = m.data.jobs[0].id.clone();
    until(&mut m, |m| m.data.jobs[0].done > 100000);
    assert_eq!(m.data.jobs[0].lanes, 4);
    m.action("pause", std::slice::from_ref(&id)).unwrap();
    until(&mut m, |m| m.data.jobs[0].state == Paused);
    assert!(m.data.jobs[0].done < LEN as u64);
    m.shutdown().unwrap();
    s.log.ranges.lock().unwrap().clear();
    id
}
fn resume(s: &Site, id: String) {
    let mut m = s.open();
    assert_eq!(m.data.jobs[0].state, Paused);
    let mut opt = m.data.settings.clone();
    opt.limit = 0;
    m.settings(opt).unwrap();
    m.action("resume", &[id]).unwrap();
    until(&mut m, |m| m.data.jobs[0].state == Finished);
}
#[test]
fn resume_after_restart() {
    let s = Site::start();
    let id = paused(&s);
    resume(&s, id);
    s.check("big.zip", 0);
    let bytes: usize = s
        .log
        .ranges
        .lock()
        .unwrap()
        .iter()
        .map(|(a, b)| b - a + 1)
        .sum();
    assert!(bytes < LEN - 50000, "previous progress not reused");
}
#[test]
fn changed_etag_discards_old_bytes() {
    let s = Site::start();
    let id = paused(&s);
    s.log.revision.store(1, Relaxed);
    resume(&s, id);
    s.check("big.zip", 1);
}
#[test]
fn truncated_part_is_retried() {
    let s = Site::start();
    let mut m = s.open();
    s.add(&mut m, "cut.bin", false);
    until(&mut m, |m| m.data.jobs[0].state == Finished);
    s.check("cut.bin", 0);
    assert!(s.log.cut.load(Relaxed) > 4);
}
#[test]
fn rejects_bad_ranges_and_http_errors() {
    let s = Site::start();
    let mut m = s.open();
    for f in ["bad.bin", "missing.bin"] {
        s.add(&mut m, f, false);
    }
    until(&mut m, |m| m.data.jobs.iter().all(|j| j.state == Failed));
    assert!(!s.root.join("bad.bin").exists() && !s.root.join("missing.bin").exists());
    assert!(m.data.jobs[1].error.contains("404"));
}
#[test]
fn response_filename_and_user_override() {
    let site = Site::start();
    let mut m = site.open();
    site.add(&mut m, "attachment", false);
    m.add(Batch {
        urls: format!("{}/attachment", site.url),
        folder: site.root.clone(),
        name: "my.txt".into(),
        later: false,
        description: "override".into(),
    })
    .unwrap();
    until(&mut m, |m| m.data.jobs.iter().all(|j| j.state == Finished));
    assert_eq!(fs::read(site.root.join("آ.zip")).unwrap(), b"abc");
    assert_eq!(fs::read(site.root.join("my.txt")).unwrap(), b"abc");
    let history = site.open();
    assert_eq!(history.data.jobs[0].category, "archive");
    assert_eq!(history.data.jobs[1].category, "document");
}
#[test]
fn batch_validation_priority_and_stop() {
    let s = Site::start();
    let mut m = s.open();
    assert!(
        m.add(Batch {
            urls: format!("{}/good.bin\nfile:///bad", s.url),
            folder: s.root.clone(),
            name: String::new(),
            later: false,
            description: String::new()
        })
        .is_err()
    );
    assert!(m.data.jobs.is_empty());
    let mut settings = m.data.settings.clone();
    settings.parallel = 1;
    settings.limit = 512;
    m.settings(settings).unwrap();
    s.add(&mut m, "one.zip", false);
    s.add(&mut m, "two.zip", false);
    m.action("up", &[m.data.jobs[1].id.clone()]).unwrap();
    assert_eq!(m.data.jobs[0].name, "two.zip");
    until(&mut m, |m| m.data.jobs[0].done > 10000);
    assert_eq!(m.data.jobs[1].state, Queued);
    m.action("stop", &[]).unwrap();
    until(&mut m, |m| m.data.jobs.iter().all(|j| j.state == Queued));
    assert!(!m.data.queues[0].enabled);
    m.shutdown().unwrap();
    let mut m = s.open();
    m.tick().unwrap();
    assert_eq!(m.data.jobs[0].state, Queued);
    let mut settings = m.data.settings.clone();
    settings.limit = 0;
    m.settings(settings).unwrap();
    m.action("start", &[]).unwrap();
    until(&mut m, |m| m.data.jobs.iter().all(|j| j.state == Finished));
    s.check("one.zip", 0);
    s.check("two.zip", 0);
}

#[test]
fn http_browser_proxy_applies_to_probe_and_all_segments() {
    // Only the simulated proxy can serve this reserved address.
    let site = Site::start();
    let mut m = site.open();
    let route = crate::proxy::Proxy {
        mode: crate::proxy::Mode::Http,
        address: site.addr.to_string(),
    };
    let batch = Batch {
        urls: "http://download.invalid/nut-proxy.zip".into(),
        name: String::new(),
        later: false,
        description: "".into(),
        folder: site.root.clone(),
    };
    m.add_with(
        batch,
        crate::model::Overrides {
            proxy: Some(route.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    until(&mut m, |m| {
        matches!(m.data.jobs[0].state, Finished | Failed)
    });
    assert_eq!(m.data.jobs[0].state, Finished, "{:?}", m.data.jobs);
    site.check("nut-proxy.zip", 0);
    assert_eq!(site.log.ranges.lock().unwrap().len(), 5);
    assert_eq!(site.open().data.jobs[0].proxy.as_ref(), Some(&route));
    assert_eq!(m.data.jobs[0].parts.iter().sum::<u64>(), LEN as u64);
}
#[test]
fn socks5_browser_proxy_sends_host_to_proxy() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let responder = thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(8)))
            .unwrap();
        let mut hello = [0; 2];
        client.read_exact(&mut hello).unwrap();
        assert_eq!(hello[0], 5);
        let mut methods = vec![0; hello[1] as usize];
        client.read_exact(&mut methods).unwrap();
        client.write_all(&[5, 0]).unwrap();
        let mut req = [0; 5];
        client.read_exact(&mut req).unwrap();
        assert_eq!(&req[..4], &[5, 1, 0, 3]);
        let mut host = vec![0; req[4] as usize];
        client.read_exact(&mut host).unwrap();
        assert_eq!(host, b"download.invalid");
        let mut port = [0; 2];
        client.read_exact(&mut port).unwrap();
        client
            .write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 80])
            .unwrap();
        respond(client, Arc::new(Log::default())).unwrap();
    });
    let site = Site::start();
    let mut m = site.open();
    let mut s = m.data.settings.clone();
    s.proxy = crate::proxy::Proxy {
        mode: crate::proxy::Mode::Socks5,
        address,
    };
    m.settings(s).unwrap();
    let batch = Batch {
        urls: "http://download.invalid/plain-socks.bin".into(),
        name: String::new(),
        later: false,
        description: "".into(),
        folder: site.root.clone(),
    };
    m.add(batch).unwrap();
    until(&mut m, |m| {
        matches!(m.data.jobs[0].state, Finished | Failed)
    });
    assert_eq!(m.data.jobs[0].state, Finished, "{:?}", m.data.jobs);
    responder.join().unwrap();
    site.check("plain-socks.bin", 0);
}
#[test]
fn queue_isolation_and_secret_free_history() {
    let s = Site::start();
    let mut m = s.open();
    let q = m
        .schedule(crate::queue::Queue {
            name: "Night".into(),
            id: String::new(),
            ..Default::default()
        })
        .unwrap();
    s.add(&mut m, "manual.zip", true);
    s.add(&mut m, "night.zip", true);
    m.assign(&[m.data.jobs[1].id.clone()], &q).unwrap();
    m.toggle_queue(&q, true).unwrap();
    until(&mut m, |m| m.data.jobs[1].state == Finished);
    assert_eq!(m.data.jobs[0].state, Waiting);
    let auth = crate::model::Overrides {
        login: "fixture-user".into(),
        password: "fixture-secret".into(),
        ..Default::default()
    };
    m.add_with(
        Batch {
            urls: "https://download.invalid/protected".into(),
            folder: s.root.clone(),
            description: String::new(),
            later: true,
            name: String::new(),
        },
        auth,
    )
    .unwrap();
    let db = fs::read_to_string(s.root.join("db/downloads.json")).unwrap();
    assert!(!db.contains("fixture-user") && !db.contains("fixture-secret"));
    m.remove_queue(&q).unwrap();
    assert_eq!(m.data.jobs[1].queue, "main");
}

#[test]
fn immediate_pause_then_resume_uses_only_one_writer() {
    let site = Site::start();
    let mut m = site.open();
    let mut opt = m.data.settings.clone();
    opt.limit = 512;
    m.settings(opt.clone()).unwrap();
    site.add(&mut m, "big.zip", false);
    let ids = [m.data.jobs[0].id.clone()];
    until(&mut m, |m| m.data.jobs[0].done > 50000);
    m.action("pause", &ids).unwrap();
    assert_eq!(m.data.jobs[0].state, Paused);
    assert_eq!(m.data.jobs[0].rate, 0);
    m.action("resume", &ids).unwrap();
    opt.limit = 0;
    m.settings(opt).unwrap();
    until(&mut m, |m| m.data.jobs[0].state == Finished);
    site.check("big.zip", 0);
    assert!(!site.root.join("big (1).zip").exists());
}

#[test]
fn selected_category_and_path_survive_completion() {
    use crate::model::{Destination, Overrides};
    let site = Site::start();
    let mut m = site.open();
    let folder = site.root.join("custom");
    let category = "@آزمون";
    m.add_with(
        Batch {
            urls: format!("{}/attachment", site.url),
            folder: site.root.clone(),
            description: String::new(),
            later: false,
            name: String::new(),
        },
        Overrides {
            destinations: vec![Destination {
                size: Some(3),
                name: "test.zip".into(),
                category: category.into(),
                folder: folder.clone(),
            }],
            remember: true,
            ..Default::default()
        },
    )
    .unwrap();
    until(&mut m, |m| m.data.jobs[0].state == Finished);
    assert_eq!(fs::read(folder.join("test.zip")).unwrap(), b"abc");
    let restored = site.open();
    assert_eq!(restored.data.jobs[0].category, category);
    assert_eq!(
        restored.data.settings.display["paths"][category],
        serde_json::json!(folder)
    );
}

#[test]
fn legacy_hidden_sidebar_is_restored_only_once() {
    let site = Site::start();
    let mut m = site.open();
    m.data.settings.categories = false;
    m.data.settings.display = serde_json::json!({"font":14});
    m.save().unwrap();
    let mut m = site.open();
    assert!(m.data.settings.categories);
    assert_eq!(m.data.settings.display["font"], 14);
    m.data.settings.categories = false;
    m.save().unwrap();
    assert!(!site.open().data.settings.categories);
}

#[test]
fn clipboard_and_export_scopes() {
    use serde_json::json;
    assert_eq!(crate::clipboard_links("nothing here"), "");
    assert_eq!(
        crate::clipboard_links("link <https://example.com/a>\r\nhttps://example.com/b"),
        "https://example.com/a\nhttps://example.com/b"
    );
    let site = Site::start();
    let mut m = site.open();
    for file in ["one.zip", "two.zip", "three.zip"] {
        site.add(&mut m, file, true);
    }
    let jobs = &mut m.data.jobs;
    jobs[0].state = Finished;
    jobs[2].queue = "second".into();
    for format in ["txt", "ef2"] {
        for (scope, count) in [("selected", 2), ("all", 3), ("queue", 1)] {
            let q =
                json!({"format":format,"queue":"main","scope":scope,"ids":[jobs[0].id,jobs[1].id]});
            let out = crate::export_data(jobs, &q).unwrap();
            let links = crate::import_text(&out, format == "ef2").unwrap();
            assert_eq!(links.lines().count(), count);
            assert!(links.contains("two.zip"));
            assert_eq!(links.contains("three.zip"), scope == "all");
            assert_eq!(links.contains("one.zip"), scope != "queue");
            if format == "ef2" {
                assert!(out.contains("filename: two.zip\r\n>"));
            }
        }
    }
}

#[test]
fn synchronization_queue_has_independent_controls() {
    let s = Site::start();
    let mut m = s.open();
    s.add(&mut m, "manual.zip", true);
    s.add(&mut m, "sync.zip", true);
    m.assign(&[m.data.jobs[1].id.clone()], "sync").unwrap();
    m.toggle_queue("sync", true).unwrap();
    assert_eq!(m.data.jobs[1].state, Queued);
    assert_eq!(m.data.jobs[0].state, Waiting);
    m.toggle_queue("sync", false).unwrap();
    m.tick().unwrap();
    assert_eq!(m.data.jobs[1].state, Queued);
    assert!(m.remove_queue("sync").is_err());
    m.toggle_queue("sync", true).unwrap();
    until(&mut m, |m| m.data.jobs[1].state == Finished);
    assert_eq!(m.data.jobs[0].state, Waiting);
    s.check("sync.zip", 0);
}
#[test]
fn speed_limiter_restores_startup_and_changes_active_transfers() {
    let site = Site::start();
    {
        let mut m = site.open();
        let mut options = m.data.settings.clone();
        options.limiter.startup = true;
        options.limiter.kib = 100;
        options.limit = 0;
        m.settings(options).unwrap();
    }
    let mut m = site.open();
    assert!(m.data.settings.limiter.enabled);
    site.add(&mut m, "limited1.zip", false);
    site.add(&mut m, "limited2.zip", false);
    until(&mut m, |m| m.data.jobs.iter().all(|j| j.done > 0));
    thread::sleep(Duration::from_millis(480));
    m.tick().unwrap();
    for job in &m.data.jobs {
        assert_eq!(job.state, Running);
        assert!(job.done < 300_000);
    }
    let mut options = m.data.settings.clone();
    options.limiter.startup = false;
    options.limiter.enabled = false;
    m.settings(options).unwrap();
    until(&mut m, |m| m.data.jobs.iter().all(|j| j.state == Finished));
    site.check("limited1.zip", 0);
    site.check("limited2.zip", 0);
    let mut options = m.data.settings.clone();
    options.limiter.enabled = true;
    m.settings(options).unwrap();
    let history = site.open();
    assert!(!history.data.settings.limiter.enabled);
    assert_eq!(history.data.settings.limiter.kib, 100);
}

#[test]
fn quota_across_connections_and_live_release() {
    let s = Site::start();
    let mut m = s.open();
    m.set_quota(crate::quota::Quota {
        enabled: true,
        mb: 1,
        ..Default::default()
    })
    .unwrap();
    s.add(&mut m, "capped.zip", false);
    until(&mut m, |m| {
        m.data.quota.blocked() && m.data.jobs[0].done == 1048576
    });
    assert!(m.warn_quota);
    assert_eq!(m.data.quota.used, 1048576);
    m.set_quota(Default::default()).unwrap();
    until(&mut m, |m| m.data.jobs[0].state == Finished);
    s.check("capped.zip", 0);
}

#[test]
fn properties_move_guards_existing_file() {
    let s = Site::start();
    let mut m = s.open();
    s.add(&mut m, "original.bin", false);
    until(&mut m, |m| m.data.jobs[0].state == Finished);
    let path = s.root.join("protected.bin");
    fs::write(&path, b"keep").unwrap();
    let mut edit = serde_json::json!({"id":m.data.jobs[0].id,"url":m.data.jobs[0].url,"path":path,"description":"moved"});
    assert!(m.update_file(&edit).is_err());
    assert_eq!(fs::read(path).unwrap(), b"keep");
    edit["path"] = serde_json::json!(s.root.join("moved.bin"));
    m.update_file(&edit).unwrap();
    s.check("moved.bin", 0);
    assert!(!s.root.join("original.bin").exists());
    assert_eq!(s.open().data.jobs[0].description, "moved");
}

#[test]
fn synchronization_preserves_old_copy_and_skips_identical_versions() {
    let s = Site::start();
    let mut m = s.open();
    s.add(&mut m, "sync.zip", true);
    m.assign(&[m.data.jobs[0].id.clone()], "sync").unwrap();
    for rev in [0, 0, 1] {
        s.log.revision.store(rev, Relaxed);
        m.toggle_queue("sync", true).unwrap();
        until(&mut m, |m| m.data.jobs[0].state == Finished);
        s.check("sync.zip", 0);
        s.check(&m.data.jobs[0].name, rev);
        if rev == 0 {
            assert_eq!(m.data.jobs[0].name, "sync.zip");
        }
    }
}

#[test]
fn stop_prevents_further_repeats() {
    let mut q = crate::queue::Queue {
        start: 1000,
        stop: 125000,
        every: 1,
        ..Default::default()
    };
    assert_eq!(q.advance(1000), Some(true));
    assert_eq!(q.advance(60000), None);
    assert_eq!(q.advance(61000), Some(true));
    assert_eq!(q.advance(125000), Some(false));
    assert_eq!(q.advance(250000), None);
}

#[test]
fn server_override_and_temp_directory() {
    let site = Site::start();
    let mut m = site.open();
    let mut s = m.data.settings.clone();
    s.connections = 32;
    let staging = site.root.join("staging");
    s.display["options"] = serde_json::json!({"tempDir":staging,"servers":[{"protocol":"http://","server":"127.0.0.1:*","count":1}],"logins":[{"user":"private"}],"browsers":[{"name":"Google Chrome","on":false,"path":"private"}]});
    m.publish_browser(&s.display["options"], &s.extensions)
        .unwrap();
    let public = fs::read_to_string(site.root.join("db/browser-options.json")).unwrap();
    assert!(!public.contains("private") && !public.contains("staging"));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&public).unwrap()["chrome"],
        false
    );
    m.settings(s).unwrap();
    site.add(&mut m, "extra.zip", false);
    until(&mut m, |m| m.data.jobs[0].state == Finished);
    let j = &m.data.jobs[0];
    assert_eq!(j.temp_root.as_ref(), Some(&staging));
    assert_eq!(j.parts, vec![LEN as u64]);
    site.check("extra.zip", 0);
}

// Run explicitly with NUT_TEST_ADAPTERS set to two comma-separated adapter names.
#[test]
#[ignore = "requires two independent network adapters and internet access"]
fn multi_network_live() {
    use crate::network::{self, Config, Rule};
    let names = std::env::var("NUT_TEST_ADAPTERS").unwrap();
    let adapters = network::adapters().unwrap();
    let selected: Vec<_> = names
        .split(',')
        .map(|name| adapters.iter().find(|a| a.name == name).unwrap())
        .collect();
    assert_eq!(selected.len(), 2);
    let s = Site::start();
    let mut m = s.open();
    let url = "https://index.crates.io/wi/nd/windows";
    let mut settings = m.data.settings.clone();
    settings.network = Config {
        enabled: true,
        links: selected
            .iter()
            .map(|a| Rule {
                id: a.id.clone(),
                name: a.name.clone(),
                selected: true,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    m.settings(settings).unwrap();
    for a in &selected {
        let data = network::test_link(
            &m.data.settings,
            None,
            &serde_json::json!({"adapter":a.id,"url":url}),
        )
        .unwrap();
        assert!((1..=524288).contains(&data["bytes"].as_u64().unwrap()));
        println!("{} probe {data}", a.name);
    }
    m.add(Batch {
        urls: url.into(),
        folder: s.root.clone(),
        name: "combined.bin".into(),
        later: false,
        description: String::new(),
    })
    .unwrap();
    let start = Instant::now();
    loop {
        m.tick().unwrap();
        if matches!(m.data.jobs[0].state, Finished | Failed) {
            break;
        }
        assert!(start.elapsed().as_secs() < 90);
        thread::sleep(Duration::from_millis(50));
    }
    let j = &m.data.jobs[0];
    assert_eq!(j.state, Finished, "{}", j.error);
    assert_eq!(j.network_stats.len(), 2);
    for a in &selected {
        let n = j.network_stats[&a.id].bytes;
        assert!(n > 0);
        println!("{} transferred {n} bytes", a.name);
    }
    assert_eq!(
        j.network_stats.values().map(|x| x.bytes).sum::<u64>(),
        j.done
    );
    // Independent sequential read on the first adapter. Small responses also
    // work on networks that stall large non-ranged requests.
    let reference = crate::http::Url::parse(url).unwrap().on(selected[0]);
    let mut bytes = Vec::new();
    let mut buf = [0; 16384];
    while bytes.len() < j.done as usize {
        let from = bytes.len() as u64;
        let to = (from + 262144).min(j.done) - 1;
        let mut response = reference.request(Some((from, to)), None).unwrap();
        assert_eq!(response.range(), Some((from, to, j.done)));
        assert_eq!(response.tag(), j.tag);
        loop {
            let n = response.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..n]);
        }
        assert_eq!(bytes.len() as u64, to + 1);
    }
    assert!(
        fs::read(s.root.join("combined.bin")).unwrap() == bytes,
        "merged bytes differ"
    );
    println!("Verified all {} bytes", bytes.len());
}

#[test]
fn multi_network_missing_route_and_job_override() {
    let site = Site::start();
    let mut m = site.open();
    let mut settings = m.data.settings.clone();
    assert!(!settings.network.enabled);
    settings.network.enabled = true;
    settings.network.links.push(crate::network::Rule {
        id: "absent-adapter".into(),
        selected: true,
        ..Default::default()
    });
    m.settings(settings).unwrap();
    m.data.queues[0].retries = 0;
    site.add(&mut m, "manual.bin", false);
    until(&mut m, |m| {
        matches!(m.data.jobs[0].state, Finished | Failed)
    });
    assert_eq!(m.data.jobs[0].state, Failed);
    assert!(site.log.ranges.lock().unwrap().is_empty());
    let id = m.data.jobs[0].id.clone();
    m.data.jobs[0].network = Some(Default::default());
    m.save().unwrap();
    drop(m);
    let mut m = site.open();
    assert!(m.data.settings.network.enabled);
    assert!(!m.data.jobs[0].network.as_ref().unwrap().enabled);
    m.action("resume", &[id]).unwrap();
    until(&mut m, |m| {
        matches!(m.data.jobs[0].state, Finished | Failed)
    });
    site.check("manual.bin", 0);
    assert!(m.data.jobs[0].network_stats.is_empty());
}

#[test]
fn manual_start_resumes_only_paused_jobs_in_the_target_queue() {
    let site = Site::start();
    let mut m = site.open();
    site.add(&mut m, "paused.bin", true);
    site.add(&mut m, "waiting.bin", true);
    site.add(&mut m, "other.bin", true);
    m.data.jobs[0].state = Paused;
    m.data.jobs[2].queue = "sync".into();
    m.data.jobs[2].state = Paused;
    m.toggle_queue("main", true).unwrap();
    assert_eq!(m.data.jobs[0].state, Paused);
    m.manual_queue("main", true).unwrap();
    until(&mut m, |m| {
        m.data.jobs[..2].iter().all(|j| j.state == Finished)
    });
    site.check("paused.bin", 0);
    site.check("waiting.bin", 0);
    assert_eq!(m.data.jobs[2].state, Paused);
}
