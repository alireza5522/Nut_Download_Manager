//! Browser and operating system proxy choices. No writes to browser/system settings.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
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

#[cfg(windows)]
include!("windows_proxy.rs");
#[cfg(unix)]
pub fn system_info() -> serde_json::Value {
    let configured = [
        "http_proxy",
        "https_proxy",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "all_proxy",
    ]
    .iter()
    .any(|k| std::env::var_os(k).is_some());
    serde_json::json!({"auto":false,"server":if configured {"(environment)"} else {""},"pac":false})
}
