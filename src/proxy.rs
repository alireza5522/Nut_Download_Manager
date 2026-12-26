//! Browser and Windows proxy choices. No writes to browser/system settings.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::process::{Child, ChildStdout, Command, Stdio};
use windows_sys::Win32::{Foundation::GlobalFree, Networking::WinHttp::*};

#[derive(Default, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    System,
    Direct,
    Http,
    Https,
    Socks5,
    Socks4,
    Pac,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct Proxy {
    pub mode: Mode,
    pub address: String,
}
impl Proxy {
    pub fn validate(&self) -> Result<()> {
        let s = &self.address;
        ensure!(
            s.len() < 2048
                && !s
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\\' | '@')),
            "Invalid proxy address"
        );
        match self.mode {
            Mode::System | Mode::Direct => ensure!(s.is_empty(), "Unexpected proxy address"),
            Mode::Pac => {
                crate::http::Url::parse(s)?;
            }
            _ => {
                let (host, port) = s.rsplit_once(':').context("Expected proxy host:port")?;
                let valid = (!host.is_empty()
                    && host.len() <= 253
                    && host
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_')))
                    || (host.starts_with('[')
                        && host.ends_with(']')
                        && host[1..host.len() - 1]
                            .parse::<std::net::Ipv6Addr>()
                            .is_ok());
                ensure!(
                    valid && port.parse::<u16>().is_ok_and(|n| n > 0),
                    "Invalid proxy host or port"
                );
            }
        }
        Ok(())
    }
}

pub fn windows_info() -> serde_json::Value {
    unsafe {
        let mut cfg = WINHTTP_CURRENT_USER_IE_PROXY_CONFIG::default();
        if WinHttpGetIEProxyConfigForCurrentUser(&mut cfg) == 0 {
            return serde_json::json!({"auto":false,"server":"","pac":false});
        }
        let mut server = if cfg.lpszProxy.is_null() {
            String::new()
        } else {
            windows::core::PCWSTR(cfg.lpszProxy)
                .to_string()
                .unwrap_or_default()
        };
        if server.contains('@') {
            server = "(configured)".into();
        }
        for ptr in [cfg.lpszProxy, cfg.lpszAutoConfigUrl, cfg.lpszProxyBypass] {
            if !ptr.is_null() {
                GlobalFree(ptr.cast());
            }
        }
        serde_json::json!({"auto":cfg.fAutoDetect!=0,"server":server,"pac":!cfg.lpszAutoConfigUrl.is_null()})
    }
}

// Windows curl adds HTTPS-proxy and remote-DNS SOCKS support to WinHTTP.
// Read the body as a stream. Only the Rust engine writes files and schedules parts.
pub struct Curl {
    child: Child,
    reader: BufReader<ChildStdout>,
    headers: Vec<(String, String)>,
    pub status: u16,
}
impl Drop for Curl {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Curl {
    pub fn open(
        url: &str,
        proxy: &Proxy,
        headers: &str,
        auth: Option<&(String, String)>,
        proxy_login: Option<&(String, String)>,
        agent: &str,
        adapter: Option<&crate::network::Adapter>,
    ) -> Result<Self> {
        let kind = match proxy.mode {
            Mode::Socks5 => "socks5h",
            Mode::Socks4 => "socks4a",
            Mode::Https => "https",
            _ => anyhow::bail!("Invalid transport"),
        };
        let exe = std::path::PathBuf::from(std::env::var_os("SystemRoot").context("Windows path")?)
            .join("System32/curl.exe");
        let mut command = Command::new(exe);
        command.creation_flags(0x08000000).args([
            "-q",
            "--silent",
            "--globoff",
            "--proto",
            "=http,https",
            "--suppress-connect-headers",
            "--include",
            "--connect-timeout",
            "12",
            "--speed-limit",
            "1",
            "--speed-time",
            "30",
            "--noproxy",
            "",
            "--proxy",
            &format!("{kind}://{}", proxy.address),
            "--config",
            "-",
        ]);
        if let Some(adapter) = adapter {
            // Windows curl binds to the source IP, not the friendly adapter name.
            let ip = adapter
                .ips
                .iter()
                .find(|ip| ip.is_ipv4())
                .or(adapter.ips.first())
                .context("Network disconnected")?;
            command
                .arg(if ip.is_ipv4() { "-4" } else { "-6" })
                .arg("--interface")
                .arg(ip.to_string());
        }
        if auth.is_none() {
            command.args([
                "--location",
                "--max-redirs",
                "10",
                "--proto-redir",
                if url.to_ascii_lowercase().starts_with("https:") {
                    "=https"
                } else {
                    "=http,https"
                },
            ]);
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("Windows curl is required for this proxy")?;
        let reader = BufReader::new(child.stdout.take().unwrap());
        let mut stream = Self {
            reader,
            child,
            status: 0,
            headers: vec![],
        };
        let mut input = stream.child.stdin.take().unwrap();
        let quote = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        writeln!(input, "url = \"{}\"", quote(url))?;
        writeln!(input, "user-agent = \"{}\"", quote(agent))?;
        if let Some((u, p)) = proxy_login {
            writeln!(input, "proxy-user = \"{}:{}\"", quote(u), quote(p))?;
        }
        for h in headers.lines() {
            writeln!(input, "header = \"{}\"", quote(h))?;
        }
        if let Some((u, p)) = auth {
            writeln!(input, "user = \"{}:{}\"", quote(u), quote(p))?;
        }
        drop(input);
        loop {
            let line = stream.line()?;
            ensure!(line.starts_with("HTTP/"), "Proxy returned no HTTP response");
            stream.status = line
                .split_whitespace()
                .nth(1)
                .context("Missing status")?
                .parse()?;
            stream.headers.clear();
            loop {
                let field = stream.line()?;
                if field.is_empty() {
                    break;
                }
                ensure!(stream.headers.len() < 500, "Excessive response headers");
                if let Some((name, value)) = field.split_once(':') {
                    stream
                        .headers
                        .push((name.to_ascii_lowercase(), value.trim().to_owned()));
                }
            }
            let redirect = auth.is_none()
                && matches!(stream.status, 301 | 302 | 303 | 307 | 308)
                && stream.headers.iter().any(|(n, _)| n == "location");
            if !(100..200).contains(&stream.status) && !redirect {
                break;
            }
        }
        Ok(stream)
    }
    fn line(&mut self) -> Result<String> {
        let mut buf = vec![];
        let n = self
            .reader
            .by_ref()
            .take(65537)
            .read_until(b'\n', &mut buf)?;
        ensure!(
            n > 0 && n <= 65536,
            "Proxy connection failed or invalid response headers"
        );
        Ok(String::from_utf8_lossy(&buf).trim().to_string())
    }
    pub fn header(&self, kind: u32) -> Option<String> {
        let field = match kind {
            WINHTTP_QUERY_CONTENT_TYPE => "content-type",
            WINHTTP_QUERY_CONTENT_ENCODING => "content-encoding",
            WINHTTP_QUERY_CONTENT_DISPOSITION => "content-disposition",
            WINHTTP_QUERY_CONTENT_LENGTH => "content-length",
            WINHTTP_QUERY_ETAG => "etag",
            WINHTTP_QUERY_LAST_MODIFIED => "last-modified",
            WINHTTP_QUERY_CONTENT_RANGE => "content-range",
            _ => return None,
        };
        self.headers
            .iter()
            .find(|(k, _)| k == field)
            .map(|(_, v)| v.clone())
    }
    pub fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.reader.read(b)?;
        if n == 0 && !self.child.wait()?.success() {
            return Err(std::io::Error::other("Proxy transfer interrupted"));
        }
        Ok(n)
    }
}
