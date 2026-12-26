//! File dialogs use a bounded pool. Only extension strings reach Windows Shell.
use crate::{model, proxy::Proxy};
use serde_json::{Value, json};
use std::sync::{Arc, Condvar, Mutex, mpsc};
struct Work {
    items: Mutex<Option<Vec<Probe>>>,
    wake: Condvar,
}
#[cfg(windows)]
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
#[cfg(windows)]
use windows::{
    Win32::{
        Graphics::Gdi::*,
        Storage::FileSystem::FILE_ATTRIBUTE_NORMAL,
        System::Com::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::HSTRING,
};

#[derive(Clone, Debug)]
pub struct Prefix {
    pub url: String,
    pub tag: String,
    pub total: u64,
    pub bytes: Vec<u8>,
}
pub struct Session {
    pub prefix: Arc<Mutex<Option<Prefix>>>,
    tx: mpsc::Sender<Value>,
    rx: mpsc::Receiver<Value>,
    pending: Arc<Work>,
    workers: usize,
    #[cfg(windows)]
    icons: Option<mpsc::Sender<String>>,
}
struct Probe {
    network: Arc<crate::network::Config>,
    url: String,
    index: Value,
    version: Value,
    proxy: Proxy,
    auth: Option<(String, String)>,
    cfg: Arc<Value>,
    early: bool,
}
impl Default for Session {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            prefix: Default::default(),
            pending: Arc::new(Work {
                items: Mutex::new(Some(Vec::new())),
                wake: Condvar::new(),
            }),
            workers: 0,
            #[cfg(windows)]
            icons: None,
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        *self.pending.items.lock().unwrap() = None;
        self.pending.wake.notify_all();
    }
}
impl Session {
    #[cfg(unix)]
    pub fn responses(&self) -> Vec<Value> {
        self.rx.try_iter().take(64).collect()
    }
    #[cfg(windows)]
    pub fn flush(&self, view: &ICoreWebView2) {
        let results: Vec<_> = self.rx.try_iter().take(64).collect();
        if !results.is_empty() {
            unsafe {
                let _ = view
                    .PostWebMessageAsJson(&HSTRING::from(json!({"previews":results}).to_string()));
            }
        }
    }
    pub fn start(&mut self, q: &Value, settings: &model::Settings) {
        let cfg = Arc::new(settings.display["options"].clone());
        let network = Arc::new(
            serde_json::from_value(q["network"].clone())
                .unwrap_or_else(|_| settings.network.clone()),
        );
        let proxy: Option<Proxy> = serde_json::from_value(q["proxy"].clone()).ok();
        let auth = q["login"].as_str().filter(|s| !s.is_empty()).map(|s| {
            (
                s.to_owned(),
                q["password"].as_str().unwrap_or_default().into(),
            )
        });
        let mut guard = self.pending.items.lock().unwrap();
        let pending = guard.as_mut().unwrap();
        if q["append"] != true {
            pending.clear();
        }
        let Some(list) = q["items"].as_array() else {
            return;
        };
        for item in list.iter().take(500).rev() {
            if let Some(url) = item["url"].as_str() {
                pending.push(Probe {
                    network: network.clone(),
                    url: url.into(),
                    early: !network.enabled
                        && q["early"] == true
                        && settings.limit == 0
                        && !settings.limiter.enabled,
                    index: item["index"].clone(),
                    version: q["version"].clone(),
                    proxy: proxy
                        .clone()
                        .unwrap_or_else(|| crate::config::route(settings, url)),
                    cfg: cfg.clone(),
                    auth: auth.clone(),
                });
            }
        }
        let count = pending.len().min(4);
        drop(guard);
        self.pending.wake.notify_all();
        // Keep workers alive while this dialog exists. Edits replace pending requests.
        while self.workers < count {
            self.workers += 1;
            let tx = self.tx.clone();
            let prefix = self.prefix.clone();
            let pending = self.pending.clone();
            std::thread::spawn(move || {
                loop {
                    let p = {
                        let guard = pending.items.lock().unwrap();
                        let mut queue = pending
                            .wake
                            .wait_while(guard, |items| items.as_ref().is_some_and(Vec::is_empty))
                            .unwrap();
                        let Some(p) = queue.as_mut().and_then(Vec::pop) else {
                            break;
                        };
                        p
                    };
                    let mut name = model::suggested(&p.url);
                    let mut size = None;
                    let mut mime = None;
                    let mut status = 0;
                    if let Ok(mut resp) = crate::config::request(&p.url, &p.proxy, p.auth, &p.cfg)
                        .and_then(|u| {
                            if let Some(plan) = crate::network::Plan::new(&p.network)? {
                                return plan.probe(&u, Some((0, 0))).map(|(r, _)| r);
                            }
                            u.request(Some((0, if p.early { 262143 } else { 0 })), None)
                        })
                        && {
                            status = resp.status;
                            matches!(resp.status, 200 | 206)
                        }
                    {
                        size = if resp.status == 206 {
                            resp.range().map(|r| r.2)
                        } else {
                            resp.len()
                        };
                        mime = resp.header(crate::http::CONTENT_TYPE);
                        if let Some(n) =
                            resp.disposition().and_then(|s| model::from_disposition(&s))
                        {
                            name = n;
                        }
                        if p.early
                            && let Some((0, end, total)) = resp.range()
                            && end < 262144
                            && let Some(tag) = resp.tag().filter(|v| v.starts_with('"'))
                        {
                            let mut bytes = vec![0; end as usize + 1];
                            let mut offset = 0;
                            while offset < bytes.len() {
                                match resp.read(&mut bytes[offset..]) {
                                    Ok(0) | Err(_) => break,
                                    Ok(n) => offset += n,
                                }
                            }
                            if offset == bytes.len() {
                                *prefix.lock().unwrap() = Some(Prefix {
                                    url: p.url.clone(),
                                    bytes,
                                    tag,
                                    total,
                                });
                            }
                        }
                    }
                    if tx.send(json!({"status":status,"index":p.index,"version":p.version,"name":name,"size":size,"mime":mime,"category":model::category(&name)})).is_err(){break;}
                }
            });
        }
    }
    #[cfg(windows)]
    pub fn icons(&mut self, q: &Value) {
        let sender = self.icons.get_or_insert_with(|| {
            let (send, recv) = mpsc::channel::<String>();
            let tx = self.tx.clone();
            std::thread::spawn(move || unsafe {
                if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
                    return;
                }
                for key in recv {
                    if let Some((size, ext)) = key.split_once('.')
                        && ext.len() <= 24
                        && ext.bytes().all(|b| b.is_ascii_alphanumeric())
                        && let Some(data) = icon(ext, size == "32")
                    {
                        let _ = tx.send(json!({"icon":key,"data":data}));
                    }
                }
                CoUninitialize();
            });
            send
        });
        if let Some(keys) = q["keys"].as_array() {
            for k in keys.iter().take(512).filter_map(Value::as_str) {
                let _ = sender.send(k.to_owned());
            }
        }
    }
}
#[cfg(windows)]
fn icon(ext: &str, big: bool) -> Option<Vec<u8>> {
    unsafe {
        let mut info = SHFILEINFOW::default();
        let flags = SHGFI_ICON
            | SHGFI_USEFILEATTRIBUTES
            | if big {
                SHGFI_LARGEICON
            } else {
                SHGFI_SMALLICON
            };
        if SHGetFileInfoW(
            &HSTRING::from(format!("file.{ext}")),
            FILE_ATTRIBUTE_NORMAL,
            Some(&mut info),
            size_of::<SHFILEINFOW>() as u32,
            flags,
        ) == 0
        {
            return None;
        }
        let h = info.hIcon;
        let n = if big { 32 } else { 16 };
        let bmp = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: n,
                biHeight: -n,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = std::ptr::null_mut();
        let dc = CreateCompatibleDC(None);
        let mut result = None;
        if !dc.is_invalid()
            && let Ok(bitmap) =
                CreateDIBSection(Some(dc), &bmp, DIB_RGB_COLORS, &mut pixels, None, 0)
        {
            let old = SelectObject(dc, bitmap.into());
            if DrawIconEx(dc, 0, 0, h, n, n, 0, None, DI_NORMAL).is_ok() {
                let _ = GdiFlush();
                let mut data =
                    std::slice::from_raw_parts(pixels.cast::<u8>(), (n * n * 4) as usize).to_vec();
                for px in data.as_chunks_mut::<4>().0 {
                    px.swap(0, 2);
                    let a = px[3] as u16;
                    for v in &mut px[..3] {
                        *v = (*v as u16 * 255).checked_div(a).unwrap_or(0).min(255) as u8;
                    }
                }
                result = Some(data);
            }
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
        }
        let _ = DeleteDC(dc);
        let _ = DestroyIcon(h);
        result
    }
}
