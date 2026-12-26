use super::*;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Media::Audio::*, NetworkManagement::Rras::*, Security::Cryptography::*};

pub fn pick(h: HWND, q: &Value) -> Result<Option<String>> {
    let kind = q["kind"].as_str().unwrap_or_default();
    #[cfg(feature = "ui-test")]
    if test_port().is_some() {
        return Ok(Some(
            match kind {
                "exe" => r"C:\QA\browser.exe",
                "wav" => r"C:\QA\bell.wav",
                "any" => r"C:\QA\scanner.dat",
                "folder" => q["initial"].as_str().unwrap_or_default(),
                _ => anyhow::bail!("Invalid picker"),
            }
            .to_owned(),
        ));
    }
    if kind == "folder" {
        return choose_folder(h, q["initial"].as_str().unwrap_or_default());
    }
    let (label, filter) = match kind {
        "wav" => (w!("Wave audio (*.wav)"), w!("*.wav")),
        "exe" => (w!("Applications (*.exe)"), w!("*.exe")),
        "any" => (w!("All files"), w!("*.*")),
        _ => anyhow::bail!("Unknown file type"),
    };
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        d.SetOptions(
            d.GetOptions()? | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM | FOS_DONTADDTORECENT,
        )?;
        d.SetFileTypes(&[Common::COMDLG_FILTERSPEC {
            pszName: label,
            pszSpec: filter,
        }])?;
        if d.Show(Some(h)).is_err() {
            return Ok(None);
        }
        let path =
            CoTaskMemPWSTR::from(d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?).to_string();
        ensure!(
            kind == "any" || path.to_ascii_lowercase().ends_with(&format!(".{kind}")),
            "Wrong file type"
        );
        Ok(Some(path))
    }
}
pub fn play(path: &str) -> Result<()> {
    ensure!(
        path.to_ascii_lowercase().ends_with(".wav") && Path::new(path).is_file(),
        "Select a valid WAV file"
    );
    if !cfg!(feature = "ui-test") {
        ensure!(
            unsafe {
                PlaySoundW(
                    http::wide(path).as_ptr(),
                    null_mut(),
                    SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
                )
            } != 0,
            "Cannot play WAV file"
        );
    }
    Ok(())
}
pub fn sound(s: &model::Settings, index: usize) {
    let event = &s.display["options"]["sounds"][index];
    if event["on"] == true
        && let Some(path) = event["file"].as_str()
    {
        let _ = play(path);
    }
}

// Protect saved credentials in the current Windows user account. Never return
// decrypted secrets to a webview, log or command line.
fn dpapi(mut data: Vec<u8>, encode: bool) -> Result<Vec<u8>> {
    ensure!(data.len() < 65536, "Password too long");
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_mut_ptr(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let success = if encode {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        data.fill(0);
        ensure!(success != 0, "Windows could not access the saved password");
        let result = if out.cbData == 0 {
            vec![]
        } else {
            let slice = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
            let bytes = slice.to_vec();
            slice.fill(0);
            bytes
        };
        windows_sys::Win32::Foundation::LocalFree(out.pbData.cast());
        Ok(result)
    }
}
pub fn seal(value: &str) -> Result<Value> {
    Ok(json!(dpapi(value.as_bytes().to_vec(), true)?))
}
fn password(blob: &Value) -> Result<String> {
    if blob.is_null() {
        return Ok(String::new());
    }
    Ok(String::from_utf8(dpapi(
        serde_json::from_value(blob.clone())?,
        false,
    )?)?)
}
pub fn subresult(q: &Value) -> Result<Value> {
    let mut data = q["data"].clone();
    if q["sender"] == "optLogin" {
        let pass = data
            .as_object_mut()
            .context("Login")?
            .remove("password")
            .unwrap_or(Value::Null);
        if let Some(p) = pass.as_str().filter(|s| !s.is_empty()) {
            data["secret"] = seal(p)?;
        }
    }
    Ok(data)
}
pub fn prepare(s: &mut model::Settings, q: &Value) -> Result<()> {
    let c = &mut s.display["options"];
    if c.is_null() {
        return Ok(());
    }
    for (input, key) in [("dialPass", "dialSecret"), ("proxyPass", "proxySecret")] {
        if input == "dialPass" && c["dialSave"] != true {
            continue;
        }
        if let Some(p) = q[input].as_str().filter(|p| !p.is_empty()) {
            ensure!(!p.chars().any(char::is_control), "Invalid password");
            c[key] = seal(p)?;
        }
    }
    if let Some(paths) = s.display["paths"].as_object() {
        for value in paths.values().filter_map(Value::as_str) {
            ensure!(
                Path::new(value).is_absolute(),
                "Choose an absolute category folder"
            );
        }
    }
    let c = &s.display["options"];
    if let Some(path) = c["tempDir"].as_str().filter(|s| !s.is_empty()) {
        ensure!(
            Path::new(path).is_absolute(),
            "Choose an absolute temporary directory"
        );
        fs::create_dir_all(path)?;
    }
    ensure!(
        c["agent"]
            .as_str()
            .is_none_or(|a| a.len() <= 1024 && !a.chars().any(char::is_control)),
        "Invalid User-Agent"
    );
    Ok(())
}
pub fn ras_entries() -> Vec<String> {
    if cfg!(feature = "ui-test") {
        return vec!["QA VPN".into()];
    }
    let mut rows = vec![RASENTRYNAMEW::default(); 16];
    let mut count = 0;
    for _ in 0..2 {
        let mut bytes = size_of_val(&rows[..]) as u32;
        rows[0].dwSize = size_of::<RASENTRYNAMEW>() as u32;
        let rc =
            unsafe { RasEnumEntriesW(null(), null(), rows.as_mut_ptr(), &mut bytes, &mut count) };
        if rc == 0 {
            return rows
                .iter()
                .take(count as usize)
                .map(|r| {
                    String::from_utf16_lossy(&r.szEntryName)
                        .trim_end_matches('\0')
                        .to_owned()
                })
                .collect();
        }
        if rc != 603 || bytes > 8 * 1024 * 1024 {
            break;
        }
        rows.resize(
            (bytes as usize).div_ceil(size_of::<RASENTRYNAMEW>()),
            Default::default(),
        );
    }
    vec![]
}
fn wide_field<const N: usize>(s: &str) -> Result<[u16; N]> {
    let w = http::wide(s);
    ensure!(w.len() <= N, "Windows connection field too long");
    let mut buffer = [0; N];
    buffer[..w.len()].copy_from_slice(&w);
    Ok(buffer)
}
pub fn dial(q: &Value, s: &model::Settings) -> Result<()> {
    let name = q["dialName"].as_str().context("Select a connection")?;
    ensure!(
        ras_entries().iter().any(|e| e == name),
        "Unknown Windows VPN or dial-up connection"
    );
    let old = &s.display["options"];
    let mut pass = q["pass"].as_str().unwrap_or_default().to_owned();
    if pass.is_empty() && q["dialName"] == old["dialName"] && q["dialUser"] == old["dialUser"] {
        pass = password(&old["dialSecret"])?;
    }
    let user = q["dialUser"].as_str().unwrap_or_default().to_owned();
    let name = name.to_owned();
    let retries = q["dialRetries"].as_u64().unwrap_or(1);
    let seconds = q["dialSeconds"].as_u64().unwrap_or(30).clamp(1, 86400);
    if cfg!(feature = "ui-test") {
        return Ok(());
    }
    ensure!(
        user.encode_utf16().count() <= 256 && pass.encode_utf16().count() <= 256,
        "Windows connection field too long"
    );
    static DIALING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::SeqCst;
    ensure!(!DIALING.swap(true, SeqCst), "Already dialing");
    std::thread::spawn(move || {
        let mut params = RASDIALPARAMSW {
            dwSize: size_of::<RASDIALPARAMSW>() as u32,
            szEntryName: wide_field(&name).unwrap_or([0; 257]),
            szUserName: wide_field(&user).unwrap_or([0; 257]),
            szPassword: wide_field(&pass).unwrap_or([0; 257]),
            ..Default::default()
        };
        unsafe {
            let mut attempt = 0;
            loop {
                let mut conn = null_mut();
                let code = RasDialW(null(), null(), &params, 0, null(), &mut conn);

                if code != 0 {
                    if !conn.is_null() {
                        RasHangUpW(conn);
                    }
                    // Retry a busy or unavailable line only. Authentication errors stop here.
                    if matches!(code, 676 | 678 | 679 | 680 | 718 | 800)
                        && (retries == 0 || attempt < retries)
                    {
                        attempt += 1;
                        std::thread::sleep(std::time::Duration::from_secs(seconds));
                        continue;
                    }
                    MessageBoxW(
                        None,
                        &HSTRING::from(format!("Windows VPN / Dial Up · {name}\nError {code}")),
                        TITLE,
                        MB_OK | MB_ICONERROR,
                    );
                }
                break;
            }
            params.szPassword.fill(0);
            DIALING.store(false, SeqCst);
        }
    });
    Ok(())
}

pub fn matches(pattern: &str, target: &str) -> bool {
    // Only '*' is special, all other characters are literal.
    let (p, t) = (pattern.as_bytes(), target.as_bytes());
    let (mut i, mut j, mut resume) = (0, 0, None);
    while j < t.len() {
        if p.get(i) == Some(&b'*') {
            i += 1;
            resume = Some((i, j))
        } else if p.get(i).is_some_and(|c| c.eq_ignore_ascii_case(&t[j])) {
            i += 1;
            j += 1
        } else if let Some((a, b)) = resume {
            j = b + 1;
            i = a;
            resume = Some((a, j))
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == b'*')
}
fn domain(url: &str) -> &str {
    url.split_once("://").map_or("", |(_, x)| {
        x.split(['/', '?', '#']).next().unwrap_or_default()
    })
}
pub fn connections(s: &model::Settings, url: &str) -> u64 {
    let Some(list) = s.display["options"]["servers"].as_array() else {
        return s.connections;
    };
    let host = domain(url);
    for r in list {
        if let (Some(protocol), Some(server), Some(n)) = (
            r["protocol"].as_str(),
            r["server"].as_str(),
            r["count"].as_u64(),
        ) && url.to_ascii_lowercase().starts_with(protocol)
            && matches(server, host)
            && n.is_power_of_two()
            && n <= 32
        {
            return n;
        }
    }
    s.connections
}
pub fn route(s: &model::Settings, url: &str) -> proxy::Proxy {
    let c = &s.display["options"];
    if matches!(
        s.proxy.mode,
        proxy::Mode::Direct | proxy::Mode::System | proxy::Mode::Pac
    ) {
        return s.proxy.clone();
    }
    let scheme = url.split(':').next().unwrap_or_default().to_lowercase();
    if c["protocols"]
        .as_array()
        .is_some_and(|a| !a.iter().any(|v| v == &scheme))
        || c["bypass"]
            .as_str()
            .unwrap_or_default()
            .split_whitespace()
            .any(|p| matches(p, domain(url)))
    {
        return proxy::Proxy {
            mode: proxy::Mode::Direct,
            address: String::new(),
        };
    }
    s.proxy.clone()
}
fn site_auth(c: &Value, url: &str) -> Result<Option<(String, String)>> {
    let Some(list) = c["logins"].as_array() else {
        return Ok(None);
    };
    if !url.to_ascii_lowercase().starts_with("https://") {
        return Ok(None);
    }
    let host = domain(url);
    let Some(path) = url.get(8 + host.len()..) else {
        return Ok(None);
    };
    let best = list
        .iter()
        .filter_map(|r| {
            if r["protocol"] != "https://" {
                return None;
            }
            let server = r["server"].as_str()?;
            let (h, prefix) = server.split_at(server.find('/').unwrap_or(server.len()));
            (h.eq_ignore_ascii_case(host)
                && path.strip_prefix(prefix).is_some_and(|rest| {
                    prefix.is_empty() || rest.is_empty() || rest.starts_with(['/', '?', '#'])
                }))
            .then_some((prefix.len(), r))
        })
        .max_by_key(|(n, _)| *n);
    if let Some((_, r)) = best {
        return Ok(Some((
            r["user"].as_str().context("Missing login")?.to_owned(),
            password(&r["secret"])?,
        )));
    }
    Ok(None)
}
pub fn request(
    url: &str,
    route: &proxy::Proxy,
    auth: Option<(String, String)>,
    cfg: &Value,
) -> Result<http::Url> {
    let auth = if auth.is_some() {
        auth
    } else {
        site_auth(cfg, url)?
    };
    let mut u = http::Url::parse(url)?.route(route, auth)?;
    if let Some(agent) = cfg["agent"].as_str().filter(|v| !v.is_empty()) {
        ensure!(!agent.chars().any(char::is_control), "Invalid User-Agent");
        u.agent = agent.to_owned();
    }
    if matches!(
        route.mode,
        proxy::Mode::Http | proxy::Mode::Https | proxy::Mode::Socks5 | proxy::Mode::Socks4
    ) && cfg["manual"] == route.address
        && cfg["proxyMode"] == serde_json::to_value(&route.mode)?
        && let Some(user) = cfg["proxyUser"].as_str().filter(|v| !v.trim().is_empty())
    {
        let pass = password(&cfg["proxySecret"])?;
        ensure!(
            !user.contains(':') && !user.chars().chain(pass.chars()).any(char::is_control),
            "Invalid proxy login"
        );
        u.proxy_login = Some((user.into(), pass));
    }
    Ok(u)
}

// Remember only the most recent cancellations for the current process.
// Nothing about a discarded link is persisted without confirmation.
#[derive(Default)]
pub struct Cancelled(std::collections::VecDeque<String>);
impl Cancelled {
    fn repeated(&mut self, url: &str) -> bool {
        if let Some(i) = self.0.iter().position(|v| v == url) {
            self.0.remove(i);
            return true;
        }
        if self.0.len() >= 64 {
            self.0.pop_front();
        }
        self.0.push_back(url.into());
        false
    }
    pub fn observe(&mut self, dialog: &Screen, m: &mut Manager) {
        let q = &dialog.params;
        let s = &mut m.data.settings;
        let c = &mut s.display["options"];
        if q["directFile"] != true || c["exceptions"]["ask"] == false {
            return;
        }
        let Some(url) = q["text"].as_str() else {
            return;
        };
        if !self.repeated(url) || cfg!(feature = "ui-test") {
            return;
        }
        let Some(list) = c["exceptions"]["list"].as_array_mut() else {
            return;
        };
        if list
            .iter()
            .any(|v| v.as_str().is_some_and(|p| matches(p, url)))
        {
            return;
        }
        let prompt = if s.lang == "fa" {
            "این نشانی به استثناهای دانلود خودکار اضافه شود؟"
        } else {
            "Add this address to the automatic download exceptions?"
        };
        let answer = unsafe {
            MessageBoxW(
                Some(dialog.h),
                &HSTRING::from(format!("{prompt}\n\n{url}")),
                TITLE,
                MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
            )
        };
        if answer == IDYES {
            list.push(json!(url));
            if let Err(e) = m.save().and_then(|_| {
                m.publish_browser(
                    &m.data.settings.display["options"],
                    &m.data.settings.extensions,
                )
            }) {
                unsafe {
                    MessageBoxW(
                        Some(dialog.h),
                        &HSTRING::from(e.to_string()),
                        TITLE,
                        MB_OK | MB_ICONERROR,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_counter_only_matches_same_url_twice() {
        let mut c = Cancelled::default();
        assert!(!c.repeated("https://example.invalid/a"));
        assert!(!c.repeated("https://example.invalid/b"));
        assert!(c.repeated("https://example.invalid/a"));
        assert!(!c.repeated("https://example.invalid/a"));
    }
    #[test]
    fn protected_login_is_scoped() {
        let record=subresult(&json!({"sender":"optLogin","data":{
            "protocol":"https://","server":"example.invalid/user","user":"demo","password":"demo-password"
        }})).unwrap();
        assert!(!record.to_string().contains("demo-password"));
        let c = json!({"logins":[record]});
        for url in [
            "http://example.invalid/user",
            "https://example.invalid.evil/user",
            "https://example.invalid/user2",
            "https://example.invalid:8000/user",
        ] {
            assert!(site_auth(&c, url).unwrap().is_none());
        }
        assert_eq!(
            site_auth(&c, "https://EXAMPLE.invalid/user/file.zip").unwrap(),
            Some(("demo".into(), "demo-password".into()))
        );
    }
    #[test]
    fn server_patterns_are_literal_except_star() {
        assert!(matches("*.example.org", "A.b.Example.org"));
        assert!(!matches("*.example.org", "a.example.org.net"));
        assert!(!matches("*.example.org", "a.example-org"));
    }
}
