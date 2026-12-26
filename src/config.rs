use super::*;
#[cfg(windows)]
include!("windows_config.rs");
#[cfg(unix)]
pub use crate::unix::{dial, password, pick_option as pick, play, ras_entries, seal};
pub fn sound(s: &model::Settings, index: usize) {
    let event = &s.display["options"]["sounds"][index];
    if event["on"] == true
        && let Some(path) = event["file"].as_str()
    {
        let _ = play(path);
    }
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
        #[cfg(unix)]
        let accepted = unix::confirm(&format!("{prompt}\n\n{url}"));
        #[cfg(windows)]
        let answer = unsafe {
            MessageBoxW(
                Some(dialog.h),
                &HSTRING::from(format!("{prompt}\n\n{url}")),
                TITLE,
                MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
            )
        };
        #[cfg(windows)]
        let accepted = answer == IDYES;
        if accepted {
            list.push(json!(url));
            if let Err(e) = m.save().and_then(|_| {
                m.publish_browser(
                    &m.data.settings.display["options"],
                    &m.data.settings.extensions,
                )
            }) {
                #[cfg(unix)]
                unix::alert(&e.to_string());
                #[cfg(windows)]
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
